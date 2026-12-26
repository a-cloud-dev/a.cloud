use std::path::Path;

use acloud_core::testing::settings::{store, stored};
use acloud_core::health::{Status, plugin_storage};
use acloud_core::testing::plugin_store::drop_roles;
use acloud_core::testing::{TestDatabase, create_database};
use acloud_core::{Cloud, CloudConfig, ServerLogin};
use sqlx::postgres::PgConnectOptions;
use sqlx::{ConnectOptions, Connection, PgConnection, PgPool, Row};

const DENIED: &str = "42501";
const APP_KEY: &str = "a key only of this test";

pub(crate) struct Instance {
    pub(crate) cloud: Cloud,
    database: TestDatabase,
    data: tempfile::TempDir,
}

async fn open(url: &str, data: &Path) -> Cloud {
    Cloud::open(&CloudConfig {
        database_url: url.to_owned(),
        data: data.to_path_buf(),
        max_connections: 4,
        app_key: APP_KEY.to_owned(),
    })
    .await
    .unwrap()
}

pub(crate) async fn instance() -> Instance {
    let base = std::env::var("DATABASE_URL").unwrap();
    let database = create_database(&base).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    Instance {
        cloud: open(&database.url, data.path()).await,
        database,
        data,
    }
}

async fn refusal(db: &PgPool, statement: &str) -> String {
    let error = sqlx::raw_sql(statement).execute(db).await.unwrap_err();
    let code = error.as_database_error().and_then(|found| found.code());
    code.unwrap_or_default().into_owned()
}

#[tokio::test]
async fn the_server_cannot_read_what_a_plugin_stores() {
    let instance = instance().await;
    let host = crate::memory::host(&instance.cloud).await;
    crate::memory::write_note(&host).await;
    let roles = crate::memory::roles_of(&instance.cloud.db).await;
    let schema: String = sqlx::query_scalar("SELECT schema_name FROM plugin_sql_schemas")
        .fetch_one(&instance.cloud.db)
        .await
        .unwrap();
    let notes = format!("SELECT title FROM \"{schema}\".notes");

    let read = refusal(&instance.cloud.db, &notes).await;
    let became_owner = refusal(&instance.cloud.db, &format!("SET ROLE \"{}\"", roles[2])).await;
    let kept = sqlx::query(&notes)
        .fetch_all(&instance.cloud.owner)
        .await
        .unwrap();

    assert_eq!(read, DENIED);
    assert_eq!(became_owner, DENIED);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].get::<String, _>(0), "kept");
    drop(host);
    let base = std::env::var("DATABASE_URL").unwrap();
    drop(instance);
    drop_roles(&mut PgConnection::connect(&base).await.unwrap(), &roles).await;
}

#[tokio::test]
async fn the_server_changes_rows_and_nothing_else() {
    let instance = instance().await;
    let db = &instance.cloud.db;

    for statement in [
        "CREATE ROLE acl_x_more",
        "CREATE SCHEMA more",
        "CREATE TABLE public.more (a int)",
        "ALTER TABLE users ADD COLUMN more int",
        "TRUNCATE users",
        "SET session_replication_role = replica",
        "SELECT rolpassword FROM pg_authid",
        "COPY settings TO PROGRAM 'true'",
    ] {
        assert_eq!(refusal(db, statement).await, DENIED, "{statement}");
    }
    assert_eq!(refusal(db, "DROP TABLE settings").await, DENIED);
    store(&instance.cloud.base, "k", "v").await.unwrap();
    let stored = stored(&instance.cloud.base, "k").await.unwrap();
    assert_eq!(stored.as_deref(), Some("v"));
}

#[tokio::test]
async fn replicas_with_one_key_share_the_login_and_starting_one_leaves_the_other_working() {
    let first = instance().await;
    let login = ServerLogin::derive(&first.database.url, APP_KEY).unwrap();

    let second = open(&first.database.url, first.data.path()).await;
    store(&first.cloud.base, "k", "v").await.unwrap();
    let mut fresh = PgConnection::connect(&login.url()).await.unwrap();
    let user: String = sqlx::query_scalar("SELECT session_user::text")
        .fetch_one(&mut fresh)
        .await
        .unwrap();

    assert_eq!(user, login.role());
    let seen = stored(&second.base, "k").await.unwrap();
    assert_eq!(seen.as_deref(), Some("v"));
}

#[tokio::test]
async fn one_plain_login_starts_and_an_administrator_login_later_lets_plugins_store() {
    let base = std::env::var("DATABASE_URL").unwrap();
    let database = create_database(&base).await.unwrap();
    let role = format!("acl_x_{}", database.url.rsplit('/').next().unwrap());
    let mut admin = PgConnection::connect(&database.url).await.unwrap();
    let plain = format!(
        "CREATE ROLE \"{role}\" LOGIN PASSWORD 'plain' NOSUPERUSER NOCREATEROLE;
         ALTER SCHEMA public OWNER TO \"{role}\"; GRANT CREATE ON DATABASE \"{}\" TO \"{role}\"",
        database.url.rsplit('/').next().unwrap()
    );
    sqlx::raw_sql(&plain).execute(&mut admin).await.unwrap();
    let options: PgConnectOptions = database.url.parse().unwrap();
    let url = options.username(&role).password("plain").to_url_lossy();
    let data = tempfile::tempdir().unwrap();

    let cloud = open(url.as_str(), data.path()).await;
    store(&cloud.base, "k", "v").await.unwrap();

    assert_eq!(cloud.server_database_url(), None);
    let check = plugin_storage(&cloud).await;
    assert_eq!(check.status, Status::Error);
    assert_eq!(check.facts, [("login", role.clone())]);
    cloud.db.close().await;
    cloud.owner.close().await;

    let cloud = open(&database.url, data.path()).await;
    let check = plugin_storage(&cloud).await;
    assert_eq!(check.status, Status::Ok);
    let host = crate::memory::host(&cloud).await;
    crate::memory::write_note(&host).await;
    let plugin_roles = crate::memory::roles_of(&cloud.db).await;
    drop(host);
    cloud.db.close().await;
    cloud.owner.close().await;
    drop_roles(&mut admin, &plugin_roles).await;
    let cleanup = format!("DROP OWNED BY \"{role}\" CASCADE; DROP ROLE \"{role}\"");
    sqlx::raw_sql(&cleanup).execute(&mut admin).await.unwrap();
}
