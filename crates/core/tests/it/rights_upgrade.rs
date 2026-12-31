use std::borrow::Cow;

use acloud_core::testing::create_database;
use sqlx::migrate::Migrator;
use sqlx::{Connection, PgConnection};

const BEFORE_RIGHTS_WAITED: i64 = 1523;
const AN_APP_WITH_A_LOGIN: &str = "
CREATE ROLE acloud_test_earlier_login NOLOGIN;
INSERT INTO plugins (id, version, runtime, manifest_json, installed_at, updated_at)
    VALUES ('notes', '1.0.0', 'component', '{}', 0, 0);
INSERT INTO plugin_sql_schemas
    (plugin_id, authority, schema_name, owner_role, migrator_role, created_at)
    VALUES ('notes', '', 's', 'o', 'm', 0);
INSERT INTO plugin_sql_logins (plugin_id, tenant, role_name, sealed_password, created_at)
    VALUES ('notes', 'main', 'acloud_test_earlier_login', '', 0)";
const MAY_APPLY: &str = "SELECT has_function_privilege('acloud_test_earlier_login',
    'acloud_plugin_host.apply(text)', 'EXECUTE')";
const FORGET_LOGIN: &str = "DROP OWNED BY acloud_test_earlier_login;
    DROP ROLE acloud_test_earlier_login";

#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_had_a_login_before_may_apply_its_rights_after_the_upgrade() {
    let made = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let mut database = PgConnection::connect(&made.url).await.unwrap();
    let all = sqlx::migrate!();
    let earlier = all.iter().filter(|one| one.version <= BEFORE_RIGHTS_WAITED);
    Migrator {
        migrations: Cow::Owned(earlier.cloned().collect()),
        ..Migrator::DEFAULT
    }
    .run(&mut database)
    .await
    .unwrap();
    sqlx::raw_sql(AN_APP_WITH_A_LOGIN)
        .execute(&mut database)
        .await
        .unwrap();

    all.run(&mut database).await.unwrap();

    let may: bool = sqlx::query_scalar(MAY_APPLY)
        .fetch_one(&mut database)
        .await
        .unwrap();
    sqlx::raw_sql(FORGET_LOGIN)
        .execute(&mut database)
        .await
        .unwrap();
    assert!(may);
}
