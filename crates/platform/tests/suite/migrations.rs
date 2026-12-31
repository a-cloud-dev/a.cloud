use acloud_core::testing::plugin_sql as stmt;
use acloud_core::testing::plugin_store as store;
use std::time::Duration;

use acloud_core::testing::holds::hold_plugin_table;
use acloud_store::{Error, Migration, Plan, Stores};
use sqlx::PgPool;

use crate::harness::{Env, NOTES, migration};

const MIGRATION_PATIENCE: Duration = Duration::from_secs(120);
const MIGRATION_HELD: Duration = Duration::from_secs(3);

#[tokio::test(flavor = "multi_thread")]
async fn a_malicious_migration_cannot_leave_its_schema() {
    let env = Env::migrated().await;
    for statements in stmt::HOSTILE_MIGRATIONS {
        let both = [migration(1, stmt::NOTES_SCHEMA), migration(2, statements)];
        let outcome = migrate(&env.sql, &both).await;
        assert!(outcome.is_err(), "accepted: {statements}");
    }

    let applied = store::applied_migrations(&env.cloud.db).await.unwrap();
    assert_eq!(applied, 1);
    let lines = env.notes(&[&["x", stmt::ADD_NOTE, "t:still works"]]).await;
    assert_eq!(lines, ["ok:1"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_migration_leaves_everything_as_before() {
    let env = Env::migrated().await;
    env.notes(&[&["x", stmt::ADD_NOTE, "t:old"]]).await;
    let second = stmt::MIGRATION_WITHOUT_TENANT;

    let both = [migration(1, stmt::NOTES_SCHEMA), migration(2, second)];
    let outcome = migrate(&env.sql, &both).await;

    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(env.titles("main").await, "ok:old");
    let lines = env.notes(&[&["q", stmt::DONE_FLAGS]]).await;
    assert!(lines[0].starts_with("err:"), "{lines:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn migrations_run_once_also_when_started_twice() {
    let env = Env::new().await;
    let second = stmt::MIGRATION_UPPERCASE;
    let first = [migration(1, stmt::NOTES_SCHEMA)];
    migrate(&env.sql, &first).await.unwrap();
    env.notes(&[&["x", stmt::ADD_NOTE, "t:a"]]).await;
    env.run(NOTES, env.ada, "beta", &[&["x", stmt::ADD_NOTE, "t:b"]])
        .await;
    let both = [migration(1, stmt::NOTES_SCHEMA), migration(2, second)];

    let (left, right) = tokio::join!(migrate(&env.sql, &both), migrate(&env.sql, &both));

    left.unwrap();
    right.unwrap();
    migrate(&env.sql, &both).await.unwrap();
    assert_eq!(env.titles("main").await, "ok:A");
    assert_eq!(env.titles("beta").await, "ok:B");
    let changed = [migration(1, stmt::OTHER_SCHEMA)];
    assert!(matches!(
        migrate(&env.sql, &changed).await,
        Err(Error::Conflict(_))
    ));
}

async fn migrate(sql: &Stores, migrations: &[Migration]) -> Result<(), Error> {
    sql.migrate(NOTES, &Plan::new(migrations, None)?).await
}

fn upgrade(env: &Env, second: &'static str) -> tokio::task::JoinHandle<Result<(), Error>> {
    let sql = env.sql.clone();
    tokio::spawn(async move {
        let both = [migration(1, stmt::NOTES_SCHEMA), migration(2, second)];
        migrate(&sql, &both).await
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_created_during_a_migration_reaches_the_new_tables() {
    let env = Env::migrated().await;
    let administrator = PgPool::connect(&env.database).await.unwrap();
    let held = hold_plugin_table(&administrator, NOTES, "notes")
        .await
        .unwrap();
    let migrating = upgrade(&env, stmt::MIGRATION_THAT_WAITS_FOR_NOTES);
    tokio::time::sleep(Duration::from_millis(300)).await;

    let asking = env.invocation(NOTES, env.ada, "gamma", &[&["q", stmt::ONE]]);
    let release = async {
        tokio::time::sleep(MIGRATION_HELD).await;
        held.rollback().await.unwrap();
    };
    let (first, ()) = tokio::join!(env.call(asking, MIGRATION_PATIENCE), release);
    let first = first.unwrap();
    migrating.await.unwrap().unwrap();
    let after = env
        .run(NOTES, env.ada, "gamma", &[&["q", stmt::COUNT_EXTRA]])
        .await;

    assert_eq!(first, ["ok:1"]);
    assert_eq!(after, ["ok:0"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_abandoned_migration_leaves_no_login_behind() {
    let env = Env::migrated().await;
    let migrating = upgrade(&env, stmt::SLOW_MIGRATION);
    let begun = async {
        while !store::migrator_can_log_in(&env.cloud.db, NOTES)
            .await
            .unwrap()
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(MIGRATION_PATIENCE, begun)
        .await
        .unwrap();
    migrating.abort();

    let mut is_open = true;
    for _ in 0..600 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        is_open = store::migrator_can_log_in(&env.cloud.db, NOTES)
            .await
            .unwrap();
        if !is_open {
            break;
        }
    }

    assert!(!is_open, "the migrator role can still log in");
}

#[tokio::test(flavor = "multi_thread")]
async fn recovery_closes_a_migrator_login_left_by_a_crash() {
    let env = Env::migrated().await;
    let role = store::migrator_role(&env.cloud.db, NOTES).await.unwrap();
    store::allow_login(&env.cloud.owner, &role).await.unwrap();

    env.sql.recover().await.unwrap();

    assert!(!store::can_log_in(&env.cloud.db, &role).await.unwrap());
}
