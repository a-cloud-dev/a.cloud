use acloud_core::capabilities::sql::SecretVault;
use acloud_core::testing::plugin_sql as stmt;
use acloud_core::testing::plugin_store as store;
use sqlx::postgres::PgConnectOptions;
use sqlx::{Connection, Executor, PgConnection};

use crate::harness::{Env, NOTES, OTHER, TestVault};

async fn login_as(env: &Env, plugin: &str, tenant: &str) -> PgConnection {
    let (role, sealed) = store::login(&env.cloud.db, plugin, tenant).await.unwrap();
    let options: PgConnectOptions = env.database.parse().unwrap();
    let options = options
        .username(&role)
        .password(&TestVault.open(&sealed).unwrap());
    let mut connection = PgConnection::connect_with(&options).await.unwrap();
    let path = format!("SET search_path = \"{}\"", schema_of(env, plugin).await);
    connection.execute(path.as_str()).await.unwrap();
    connection
}

async fn schema_of(env: &Env, plugin: &str) -> String {
    store::schema_name(&env.cloud.db, plugin).await.unwrap()
}

const NO_PRIVILEGE: &str = "42501";

async fn assert_database_refuses(connection: &mut PgConnection, statement: &str) {
    let outcome = connection.execute(statement).await;
    let code = outcome.err().and_then(|error| {
        error
            .as_database_error()?
            .code()
            .map(|code| code.into_owned())
    });
    assert_eq!(code.as_deref(), Some(NO_PRIVILEGE), "{statement}");
}

async fn two_stores() -> Env {
    let env = Env::migrated().await;
    env.migrate(OTHER).await;
    for (plugin, tenant) in [(NOTES, "main"), (NOTES, "beta"), (OTHER, "main")] {
        let title = format!("t:{plugin} {tenant}");
        let add: &[&[&str]] = &[&["x", stmt::ADD_NOTE, &title]];
        env.run(plugin, env.ada, tenant, add).await;
    }
    env
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_parser_a_login_reaches_nothing_outside_its_schema() {
    let env = two_stores().await;
    let mut login = login_as(&env, NOTES, "main").await;
    let theirs = schema_of(&env, OTHER).await;
    let own = schema_of(&env, NOTES).await;
    let owner = store::owner_role(&env.cloud.db, NOTES).await.unwrap();

    let visible = store::visible_notes(&mut login).await.unwrap();
    assert_eq!(visible, 1);

    for statement in stmt::outside_statements(&own, &theirs, &owner) {
        assert_database_refuses(&mut login, &statement).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_parser_a_login_cannot_change_its_tenant() {
    let env = two_stores().await;
    let mut login = login_as(&env, NOTES, "main").await;
    for trick in [
        stmt::SET_TENANT,
        "SET acloud.tenant = 'beta'",
        stmt::SET_ROW_SECURITY_OFF,
        "SET search_path = pg_catalog, public",
        "RESET ROLE",
        "RESET ALL",
        stmt::ONE,
    ] {
        login.execute(trick).await.unwrap();
        let _ = login.execute("SET row_security = on").await;
        let schema = schema_of(&env, NOTES).await;
        let path = format!("SET search_path = \"{schema}\"");
        login.execute(path.as_str()).await.unwrap();
        let titles = store::visible_titles(&mut login).await.unwrap();
        assert_eq!(titles, "notes main", "after {trick}");
    }
    login.execute("SET row_security = off").await.unwrap();
    assert!(login.execute(stmt::UNORDERED_TITLES).await.is_err());
    login.execute("SET row_security = on").await.unwrap();
    assert_database_refuses(&mut login, stmt::PLANT_IN_BETA).await;
    assert_database_refuses(&mut login, stmt::MOVE_TO_BETA).await;
    let changed = login.execute(stmt::DELETE_BETA).await.unwrap();
    assert_eq!(changed.rows_affected(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_meets_the_parser_before_the_database() {
    let env = two_stores().await;
    let refused: &[&[&str]] = &[
        &["q", stmt::SET_OTHER_SETTING],
        &["q", stmt::SLEEP],
        &["q", "NOTIFY x"],
        &["q", "SET ROLE acloud"],
    ];

    let lines = env.notes(refused).await;

    assert!(
        lines.iter().all(|line| line.contains("statement refused")),
        "{lines:?}"
    );
}
