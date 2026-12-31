use std::borrow::Cow;

use acloud_core::testing::{TestDatabase, create_database};
use acloud_core::{Cloud, CloudConfig};
use sqlx::migrate::{Migration, MigrationType, Migrator};
use sqlx::{Connection, PgConnection};

const NEWEST_OF_0_6: i64 = 1060;
const NEWEST_OF_DEVELOPMENT: i64 = 1310;

const EVERYTHING: &str = "
SELECT string_agg(line, E'\\n' ORDER BY line) FROM (
    SELECT format('database %s', xmin) AS line FROM pg_database WHERE datname = current_database()
    UNION ALL SELECT format('schema %s %s', nspname, xmin) FROM pg_namespace
    UNION ALL SELECT format('relation %s %s', oid, xmin) FROM pg_class
    UNION ALL SELECT format('function %s %s', oid, xmin) FROM pg_proc
    UNION ALL SELECT format('kept %s %s %s', ctid, xmin, note) FROM kept
    UNION ALL SELECT format('history %s %s %s', ctid, xmin, version) FROM _sqlx_migrations
) AS lines";

#[tokio::test(flavor = "multi_thread")]
async fn a_database_of_0_6_is_refused_in_plain_words_and_left_as_it_was() {
    refused_and_untouched(NEWEST_OF_0_6).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_database_of_a_development_version_is_refused_and_left_as_it_was() {
    refused_and_untouched(NEWEST_OF_DEVELOPMENT).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_starts_on_a_newer_database_that_bears_its_version() {
    let ours = env!("CARGO_PKG_VERSION").replace('.', " ");

    for marked in [
        format!("one more table bears {ours}"),
        "a column bears 0 8 0".to_owned(),
    ] {
        let opened = opened_after(&marked).await;

        assert_eq!(opened, Ok(()), "{marked}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_refuses_a_newer_database_that_does_not_bear_its_version() {
    for marked in [
        "a table is gone",
        "a column is gone bears 999 0 0",
        "bears many",
    ] {
        let refused = opened_after(marked).await.unwrap_err();

        for part in ["newer version", "9001", env!("CARGO_PKG_VERSION"), "backup"] {
            assert!(refused.contains(part), "{refused}");
        }
    }
}

async fn opened_after(newer_step: &str) -> Result<(), String> {
    let made = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let data = tempfile::tempdir().unwrap();
    let config = CloudConfig {
        database_url: made.url.clone(),
        data: data.path().to_path_buf(),
        max_connections: 2,
        app_key: "a key only of the tests".to_owned(),
    };
    drop(Cloud::open(&config).await.unwrap());
    let mut database = PgConnection::connect(&made.url).await.unwrap();
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (9001, $1, true, decode('00', 'hex'), 1)",
    )
    .bind(newer_step)
    .execute(&mut database)
    .await
    .unwrap();
    let opened = Cloud::open(&config).await;
    opened.map(drop).map_err(|error| error.to_string())
}

async fn refused_and_untouched(newest: i64) {
    let made = earlier_database(newest).await;
    let data = tempfile::tempdir().unwrap();
    let mut database = PgConnection::connect(&made.url).await.unwrap();
    let before = everything(&mut database).await;

    let refused = Cloud::open(&CloudConfig {
        database_url: made.url.clone(),
        data: data.path().to_path_buf(),
        max_connections: 2,
        app_key: "a key only of the tests".to_owned(),
    })
    .await
    .err()
    .unwrap()
    .to_string();

    for part in [
        "earlier version",
        "nothing in it was changed",
        "docs/install.md",
    ] {
        assert!(refused.contains(part), "{refused}");
    }
    assert_eq!(everything(&mut database).await, before);
}

async fn earlier_database(newest: i64) -> TestDatabase {
    let made = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let mut database = PgConnection::connect(&made.url).await.unwrap();
    let history = [
        (
            1,
            "CREATE TABLE kept (note text); INSERT INTO kept VALUES ('mine')",
        ),
        (newest, "SELECT 1"),
    ];
    Migrator {
        migrations: Cow::Owned(history.map(migration).to_vec()),
        ..Migrator::DEFAULT
    }
    .run(&mut database)
    .await
    .unwrap();
    database.close().await.unwrap();
    made
}

fn migration((version, sql): (i64, &'static str)) -> Migration {
    Migration::new(
        version,
        Cow::Borrowed("earlier"),
        MigrationType::Simple,
        Cow::Borrowed(sql),
        false,
    )
}

async fn everything(database: &mut PgConnection) -> String {
    sqlx::query_scalar(EVERYTHING)
        .fetch_one(database)
        .await
        .unwrap()
}
