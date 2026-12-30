use acloud_core::testing::haste::{hurried, lasts_longer};
use acloud_core::testing::holds::hold_written;
use acloud_core::testing::plugin_sql as stmt;
use acloud_core::testing::plugin_store as store;
use acloud_platform::{FileOpeners, purge_app};
use acloud_rights::Error as CapabilityError;
use std::sync::Arc;
use std::time::Duration;

use acloud_core::backup::AppKey;
use acloud_platform::{DefaultFor, Whose};
use acloud_store::{Limits, Mode, Stores};

use crate::harness::{Env, NOTES, TestVault, open_cloud};
use crate::switching::turn;
use acloud_platform::testing::app_data::tables_that_outlive_deletion;

const KEY: AppKey<'static> = AppKey {
    value: "a test key that only this test knows",
    from_environment: true,
};

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_brings_back_plugin_stores_and_their_walls() {
    let env = Env::migrated().await;
    env.notes(&[&["x", stmt::ADD_NOTE, "t:main row"]]).await;
    env.run(
        NOTES,
        env.ada,
        "beta",
        &[&["x", stmt::ADD_NOTE, "t:beta row"]],
    )
    .await;
    let dir = tempfile::tempdir().unwrap();
    let manifest = env.cloud.backups.create(dir.path(), KEY).await.unwrap();
    assert_eq!(manifest.plugin_tables.len(), 2);

    let (cloud, database, _data) = open_cloud().await;
    cloud.backups.restore(dir.path(), KEY).await.unwrap();
    let sql = Stores::new(
        cloud.db.clone(),
        cloud.owner.clone(),
        Arc::new(TestVault),
        Limits::default(),
    );
    let mut titles = Vec::new();
    for tenant in ["main", "beta"] {
        let mut session = sql.session(NOTES, tenant, Mode::Write);
        session.query(stmt::ADD_NEW_NOTE, &[]).await.unwrap();
        let found = session.query(stmt::ALL_NOTES, &[]).await.unwrap();
        titles.push(found.rows.len());
    }

    assert_eq!(titles, [2, 2]);
    let roles = store::plugin_roles(&cloud.db).await.unwrap();
    cloud.db.close().await;
    drop(database);
    let mut admin = env.cloud.db.acquire().await.unwrap();
    store::drop_roles(&mut admin, &roles).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_table_of_an_app_is_refused_before_anything_is_kept() {
    let env = Env::migrated().await;
    env.notes(&[&["x", stmt::ADD_NOTE, "t:main row"]]).await;
    let dir = tempfile::tempdir().unwrap();
    let manifest = env.cloud.backups.create(dir.path(), KEY).await.unwrap();
    let table = &manifest.plugin_tables[0].name;
    let file = dir.path().join("tables").join(format!("{table}.copy"));
    std::fs::write(file, "damaged").unwrap();
    let (cloud, _database, _data) = open_cloud().await;

    let refused = cloud.backups.restore(dir.path(), KEY).await;

    assert!(refused.is_err());
    assert_eq!(cloud.users.count().await.unwrap(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stored_name_that_carries_a_statement_is_never_run() {
    let env = Env::migrated().await;
    env.remove(NOTES).await;
    let schema = store::schema_name(&env.cloud.db, NOTES).await.unwrap();
    let hostile = format!("{schema}\" CASCADE; CREATE TABLE stolen (); --");
    store::rename_schema(&env.cloud.db, NOTES, &hostile)
        .await
        .unwrap();

    let purged = purge_app(&env.cloud, &env.sql, NOTES, &env.cloud.by(env.ada)).await;

    assert!(purged.is_err());
    let roles = store::plugin_role_count(&env.cloud.db).await.unwrap();
    assert!(roles > 0);
    store::rename_schema(&env.cloud.db, NOTES, &schema)
        .await
        .unwrap();
    purge_app(&env.cloud, &env.sql, NOTES, &env.cloud.by(env.ada))
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn data_stays_until_an_operator_purges_it() {
    let env = Env::migrated().await;
    env.notes(&[&["x", stmt::ADD_NOTE, "t:kept"]]).await;
    let before = store::plugin_role_count(&env.cloud.db).await.unwrap();
    assert_eq!(before, 2);
    assert!(
        purge_app(&env.cloud, &env.sql, NOTES, &env.cloud.by(env.ada))
            .await
            .is_err()
    );
    assert_eq!(env.titles("main").await, "ok:kept");
    env.remove(NOTES).await;
    assert!(
        purge_app(&env.cloud, &env.sql, NOTES, &env.cloud.by(env.bob))
            .await
            .is_err()
    );

    purge_app(&env.cloud, &env.sql, NOTES, &env.cloud.by(env.ada))
        .await
        .unwrap();

    let after = store::plugin_role_count(&env.cloud.db).await.unwrap();
    assert_eq!(after, 0);
    let left = tables_that_outlive_deletion(&env.cloud.db).await.unwrap();
    assert_eq!(left, Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn only_data_left_by_a_removed_app_can_be_deleted() {
    let env = Env::new().await;

    for id in ["files", "never-installed"] {
        let refused = purge_app(&env.cloud, &env.sql, id, &env.cloud.by(env.ada)).await;

        assert!(
            matches!(refused, Err(CapabilityError::NotFound)),
            "{id}: {refused:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_that_arrives_after_the_removal_is_refused() {
    let env = Env::new().await;
    env.remove(NOTES).await;
    let late = DefaultFor {
        tenant: "main",
        whose: Whose::Person(env.ada),
        extension: "txt",
    };

    let written = FileOpeners::new(env.cloud.db.clone())
        .set(late, NOTES)
        .await;
    let kept = FileOpeners::new(env.cloud.db.clone())
        .defaults("main", env.ada)
        .await
        .unwrap();

    assert!(written.is_err());
    assert!(kept.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_busy_app_can_still_be_switched_off() {
    let env = Env::new().await;
    let writing = hold_written(&env.cloud.db, NOTES).await.unwrap();

    let switched = turn(&env.cloud, NOTES, false);
    let done = tokio::time::timeout(Duration::from_secs(8), switched).await;

    writing.rollback().await.unwrap();
    assert!(matches!(done, Ok(Ok(_))), "{done:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_the_data_of_an_app_may_last_longer_than_other_statements() {
    let env = Env::migrated().await;
    env.remove(NOTES).await;
    lasts_longer(&env.cloud.owner, "DELETE ON plugin_sql_schemas")
        .await
        .unwrap();
    let mut short = env.cloud.clone();
    short.owner = hurried(&env.cloud.owner).await.unwrap();

    purge_app(&short, &env.sql, NOTES, &env.cloud.by(env.ada))
        .await
        .unwrap();

    let left = store::plugin_role_count(&env.cloud.db).await.unwrap();
    assert_eq!(left, 0);
}
