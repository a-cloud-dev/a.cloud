use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use acloud_core::capabilities::sql::{Migration, SecretVault, SqlHost, SqlLimits, VaultError};
use acloud_core::capabilities::{CapabilityError, Invocation, Principal};
use acloud_core::testing::create_database;
use acloud_core::{Cloud, CloudConfig};

const MIB: u64 = 1024 * 1024;
const ALLOWED_GROWTH: u64 = 80 * MIB;

pub(crate) struct PlainVault;

impl SecretVault for PlainVault {
    fn seal(&self, plain: &str) -> Result<String, VaultError> {
        Ok(plain.to_owned())
    }

    fn open(&self, sealed: &str) -> Result<String, VaultError> {
        Ok(sealed.to_owned())
    }
}

fn resident() -> u64 {
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let kib: u64 = String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    kib * 1024
}

async fn growth_during<T>(work: impl Future<Output = T>) -> (T, u64) {
    let before = resident();
    let peak = Arc::new(AtomicU64::new(before));
    let done = Arc::new(AtomicBool::new(false));
    let (seen, stop) = (peak.clone(), done.clone());
    let sampler = std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            seen.fetch_max(resident(), Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    let outcome = work.await;
    done.store(true, Ordering::Relaxed);
    sampler.join().unwrap();
    (outcome, peak.load(Ordering::Relaxed).saturating_sub(before))
}

fn huge(seed: &str) -> String {
    let mut text = seed.to_owned();
    for _ in 0..7 {
        text = format!("replace({text}, 'a', 'aaaaaaaaaa')");
    }
    format!("replace({text}, 'a', 'aaa')")
}

fn statements() -> Vec<String> {
    let value = huge("'aaaaaaaaaa'");
    vec![
        format!("SELECT CAST({value} AS bigint)"),
        format!("SELECT {value}"),
        "WITH RECURSIVE t AS (SELECT 'aaaaaaaaaaaaaaaa' AS s, 0 AS n UNION ALL
         SELECT s || s, n + 1 FROM t WHERE n < 24) SELECT s FROM t WHERE n = 24"
            .to_owned(),
        format!("INSERT INTO notes (title) VALUES ('x') RETURNING {value}"),
        format!(
            "MERGE INTO notes USING (SELECT 1 AS one) s ON false
             WHEN NOT MATCHED THEN INSERT (title) VALUES ('m') RETURNING {value}"
        ),
    ]
}

pub(crate) async fn host(cloud: &Cloud) -> SqlHost {
    for statement in [
        "INSERT INTO plugins (id, version, runtime, manifest_json, enabled, status,
         installed_at, updated_at) VALUES ('notes', '1', 'component', '{}', false, 'disabled', 0, 0)",
        "INSERT INTO plugin_component_authorities (id, trusted) VALUES ('a', true)",
        "INSERT INTO plugin_component_publishers (plugin_id, authority) VALUES ('notes', 'a')",
    ] {
        sqlx::query(statement).execute(&cloud.db).await.unwrap();
    }
    let host = SqlHost::new(
        cloud,
        Arc::new(PlainVault),
        SqlLimits {
            temp_file_kib: 4 * 1024 * 1024,
            statement_timeout: Duration::from_secs(60),
            ..SqlLimits::default()
        },
    );
    let schema = Migration {
        number: 1,
        name: "notes".into(),
        statements: "CREATE TABLE notes (tenant text NOT NULL, title text NOT NULL)".into(),
    };
    host.migrate("notes", &[schema]).await.unwrap();
    host
}

pub(crate) async fn roles_of(db: &sqlx::PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT role_name FROM plugin_sql_logins UNION ALL SELECT migrator_role
         FROM plugin_sql_schemas UNION ALL SELECT owner_role FROM plugin_sql_schemas",
    )
    .fetch_all(db)
    .await
    .unwrap()
}

type Outcome = (Result<usize, CapabilityError>, u64);

pub(crate) fn invocation() -> Invocation {
    Invocation {
        scope: "workspace".into(),
        generation: 1,
        tenant: "main".into(),
        plugin: "notes".into(),
        digest: String::new(),
        principal: Principal::User(1),
    }
}

pub(crate) async fn write_note(host: &SqlHost) {
    let mut session = host.session(&invocation());
    session
        .query("INSERT INTO notes (title) VALUES ('kept')", &[])
        .await
        .unwrap();
}

async fn measure(host: &SqlHost) -> (Vec<Outcome>, Result<(), CapabilityError>) {
    let mut session = host.session(&invocation());
    let mut outcomes = Vec::new();
    for statement in statements() {
        let (outcome, grown) = growth_during(session.query(&statement, &[])).await;
        outcomes.push((outcome.map(|rows| rows.rows.len()), grown));
    }
    let left = session.query("SELECT count(*) FROM notes", &[]).await;
    (outcomes, left.map(drop))
}

fn assert_bounded(outcomes: &[Outcome]) {
    for (number, (outcome, grown)) in outcomes.iter().enumerate() {
        let report = format!(
            "statement {number}: {} MiB growth, {outcome:?}\n",
            grown / MIB
        );
        std::io::Write::write_all(&mut std::io::stdout(), report.as_bytes()).unwrap();
    }
    for (number, (outcome, grown)) in outcomes.iter().enumerate() {
        assert!(
            matches!(outcome, Err(CapabilityError::Limit(_))),
            "statement {number}: {outcome:?}"
        );
        assert!(
            *grown < ALLOWED_GROWTH,
            "statement {number}: {} MiB",
            grown / MIB
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_huge_value_is_refused_before_this_process_holds_it() {
    let base = std::env::var("DATABASE_URL").unwrap();
    let database = create_database(&base).await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cloud = Cloud::open(&CloudConfig {
        database_url: database.url.clone(),
        data: dir.path().to_path_buf(),
        max_connections: 4,
        app_key: "a key only of the tests".to_owned(),
    })
    .await
    .unwrap();
    let host = host(&cloud).await;
    let (outcomes, left) = measure(&host).await;
    let roles = roles_of(&cloud.db).await;
    cloud.db.close().await;
    drop(database);
    let mut admin = <sqlx::PgConnection as sqlx::Connection>::connect(&base)
        .await
        .unwrap();
    for role in roles {
        let statement = format!("DROP ROLE IF EXISTS \"{role}\"");
        sqlx::query(&statement).execute(&mut admin).await.unwrap();
    }

    assert_bounded(&outcomes);
    assert!(left.is_ok(), "{left:?}");
}
