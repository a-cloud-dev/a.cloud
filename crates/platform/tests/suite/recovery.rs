use std::sync::Arc;

use acloud_core::backup::AppKey;
use acloud_core::capabilities::sql::{SqlHost, SqlLimits};
use acloud_core::capabilities::{Invocation, Principal};

use crate::harness::{Env, NOTES, TestVault, open_cloud};

const ADD: &str = "INSERT INTO notes (title) VALUES ($1)";
const KEY: AppKey<'static> = AppKey {
    value: "a test key that only this test knows",
    from_environment: true,
};

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_brings_back_plugin_stores_and_their_walls() {
    let env = Env::migrated().await;
    env.notes(&[&["x", ADD, "t:main row"]]).await;
    env.run(NOTES, env.ada, "beta", &[&["x", ADD, "t:beta row"]])
        .await;
    let dir = tempfile::tempdir().unwrap();
    let manifest = env.cloud.backups.create(dir.path(), KEY).await.unwrap();
    assert_eq!(manifest.plugin_tables.len(), 2);

    let (cloud, database, _data) = open_cloud().await;
    cloud.backups.restore(dir.path(), KEY).await.unwrap();
    let sql = SqlHost::new(cloud.db.clone(), Arc::new(TestVault), SqlLimits::default());
    let mut titles = Vec::new();
    for tenant in ["main", "beta"] {
        let mut session = sql.session(&Invocation {
            scope: "workspace".into(),
            generation: env.generation,
            tenant: tenant.into(),
            plugin: NOTES.into(),
            digest: String::new(),
            principal: Principal::User(env.ada),
        });
        session
            .query("INSERT INTO notes (title) VALUES ('new')", &[])
            .await
            .unwrap();
        let found = session
            .query("SELECT id, title FROM notes ORDER BY id", &[])
            .await
            .unwrap();
        titles.push(found.rows.len());
    }

    assert_eq!(titles, [2, 2]);
    let roles: Vec<String> = sqlx::query_scalar(
        "SELECT role_name FROM plugin_sql_logins UNION ALL SELECT owner_role
         FROM plugin_sql_schemas UNION ALL SELECT migrator_role FROM plugin_sql_schemas",
    )
    .fetch_all(&cloud.db)
    .await
    .unwrap();
    cloud.db.close().await;
    drop(database);
    for role in roles {
        sqlx::query(&format!("DROP ROLE IF EXISTS \"{role}\""))
            .execute(&env.cloud.db)
            .await
            .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn data_stays_until_an_operator_purges_it() {
    let env = Env::migrated().await;
    env.notes(&[&["x", ADD, "t:kept"]]).await;
    let roles = "SELECT count(*) FROM pg_roles WHERE rolname IN (
        SELECT owner_role FROM plugin_sql_schemas UNION SELECT role_name FROM plugin_sql_logins)";
    let before: i64 = sqlx::query_scalar(roles)
        .fetch_one(&env.cloud.db)
        .await
        .unwrap();
    assert_eq!(before, 2);
    assert!(env.sql.purge(NOTES, env.bob).await.is_err());
    assert_eq!(env.titles("main").await, "ok:kept");

    env.sql.purge(NOTES, env.ada).await.unwrap();

    let after: i64 = sqlx::query_scalar(roles)
        .fetch_one(&env.cloud.db)
        .await
        .unwrap();
    assert_eq!(after, 0);
    assert!(env.titles("main").await.starts_with("err:invalid:"));
}
