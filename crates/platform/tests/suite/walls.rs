use acloud_core::capabilities::sql::SecretVault;
use sqlx::postgres::PgConnectOptions;
use sqlx::{Connection, Executor, PgConnection};

use crate::harness::{Env, NOTES, OTHER, TestVault};

async fn login_as(env: &Env, plugin: &str, tenant: &str) -> PgConnection {
    let (role, sealed): (String, String) = sqlx::query_as(
        "SELECT role_name, sealed_password FROM plugin_sql_logins
         WHERE plugin_id = $1 AND tenant = $2",
    )
    .bind(plugin)
    .bind(tenant)
    .fetch_one(&env.cloud.db)
    .await
    .unwrap();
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
    sqlx::query_scalar("SELECT schema_name FROM plugin_sql_schemas WHERE plugin_id = $1")
        .bind(plugin)
        .fetch_one(&env.cloud.db)
        .await
        .unwrap()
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
        let add: &[&[&str]] = &[&["x", "INSERT INTO notes (title) VALUES ($1)", &title]];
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
    let owner: String =
        sqlx::query_scalar("SELECT owner_role FROM plugin_sql_schemas WHERE plugin_id = $1")
            .bind(NOTES)
            .fetch_one(&env.cloud.db)
            .await
            .unwrap();

    let visible: i64 = sqlx::query_scalar("SELECT count(*) FROM notes")
        .fetch_one(&mut login)
        .await
        .unwrap();
    assert_eq!(visible, 1);

    let statements = [
        "SELECT * FROM public.users".to_owned(),
        "SELECT * FROM public.plugin_sql_logins".to_owned(),
        "UPDATE public.users SET is_admin = true".to_owned(),
        format!("SELECT * FROM {theirs}.notes"),
        format!("DELETE FROM {theirs}.notes"),
        "SET ROLE acloud".to_owned(),
        format!("SET ROLE {owner}"),
        "SET SESSION AUTHORIZATION acloud".to_owned(),
        format!("CREATE TABLE {own}.more (a int)"),
        "CREATE TABLE public.more (a int)".to_owned(),
        "CREATE TEMPORARY TABLE more (a int)".to_owned(),
        "CREATE SCHEMA more".to_owned(),
        "CREATE DATABASE more".to_owned(),
        "CREATE ROLE more".to_owned(),
        "CREATE EXTENSION dblink".to_owned(),
        "SELECT pg_read_file('postgresql.conf')".to_owned(),
        "SELECT pg_ls_dir('.')".to_owned(),
        "COPY notes TO PROGRAM 'true'".to_owned(),
        "COPY notes TO '/tmp/acloud-should-not-exist'".to_owned(),
        "SELECT lo_create(0)".to_owned(),
        "SELECT lo_from_bytea(0, 'x')".to_owned(),
        "SELECT lo_import('/etc/hosts')".to_owned(),
        "SELECT pg_advisory_lock(1)".to_owned(),
        "SELECT pg_try_advisory_xact_lock(1)".to_owned(),
        "SELECT pg_notify('x', 'y')".to_owned(),
        "SELECT pg_sleep(1)".to_owned(),
        "ALTER TABLE notes DISABLE ROW LEVEL SECURITY".to_owned(),
        "DROP POLICY acloud_tenant ON notes".to_owned(),
        "TRUNCATE notes".to_owned(),
        "SET session_replication_role = replica".to_owned(),
        "SET log_statement = 'none'".to_owned(),
        "CREATE OR REPLACE FUNCTION acloud_plugin_host.tenant() RETURNS text
         LANGUAGE sql AS 'SELECT ''beta'''"
            .to_owned(),
        "SELECT acloud_plugin_host.record_migration(9, 'x', 'x', 'x', 0)".to_owned(),
    ];
    for statement in statements {
        assert_database_refuses(&mut login, &statement).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_parser_a_login_cannot_change_its_tenant() {
    let env = two_stores().await;
    let mut login = login_as(&env, NOTES, "main").await;
    let visible = "SELECT coalesce(string_agg(title, ','), '') FROM notes";

    for trick in [
        "SELECT set_config('acloud.tenant', 'beta', false)",
        "SET acloud.tenant = 'beta'",
        "SELECT set_config('row_security', 'off', false)",
        "SET search_path = pg_catalog, public",
        "RESET ROLE",
        "RESET ALL",
        "SELECT 1",
    ] {
        login.execute(trick).await.unwrap();
        let _ = login.execute("SET row_security = on").await;
        let schema = schema_of(&env, NOTES).await;
        let path = format!("SET search_path = \"{schema}\"");
        login.execute(path.as_str()).await.unwrap();
        let titles: String = sqlx::query_scalar(visible)
            .fetch_one(&mut login)
            .await
            .unwrap();
        assert_eq!(titles, "notes main", "after {trick}");
    }
    login.execute("SET row_security = off").await.unwrap();
    assert!(login.execute("SELECT title FROM notes").await.is_err());
    login.execute("SET row_security = on").await.unwrap();
    assert_database_refuses(
        &mut login,
        "INSERT INTO notes (tenant, title) VALUES ('beta', 'planted')",
    )
    .await;
    assert_database_refuses(&mut login, "UPDATE notes SET tenant = 'beta'").await;
    let changed = login
        .execute("DELETE FROM notes WHERE tenant = 'beta'")
        .await
        .unwrap();
    assert_eq!(changed.rows_affected(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_meets_the_parser_before_the_database() {
    let env = two_stores().await;
    let refused: &[&[&str]] = &[
        &["q", "SELECT set_config('a.b', 'c', false)"],
        &["q", "SELECT pg_sleep(1)"],
        &["q", "NOTIFY x"],
        &["q", "SET ROLE acloud"],
    ];

    let lines = env.notes(refused).await;

    assert!(
        lines.iter().all(|line| line.contains("statement refused")),
        "{lines:?}"
    );
}
