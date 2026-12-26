use std::time::Duration;

use acloud_base::Error;
use acloud_core::iam::Principal;
use sqlx::{PgPool, Postgres, Transaction};

use crate::kit::*;

const ADMIN_SET_LOCK: i64 = -2;
const UNKNOWN_RESOURCE: i64 = 1;

const WAITS_FOR_THE_LOCK: &str = "SELECT EXISTS (SELECT 1 FROM pg_locks l
    JOIN pg_database d ON d.oid = l.database
    WHERE d.datname = current_database() AND l.locktype = 'advisory' AND NOT l.granted)";

async fn holding_the_admin_lock(db: &PgPool) -> Transaction<'static, Postgres> {
    let mut tx = db.begin().await.expect("transaction");
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(ADMIN_SET_LOCK)
        .execute(&mut *tx)
        .await
        .expect("lock");
    tx
}

async fn commit_once_waited_for(db: &PgPool, held: Transaction<'static, Postgres>) {
    let waited = async {
        while !sqlx::query_scalar::<_, bool>(WAITS_FOR_THE_LOCK)
            .fetch_one(db)
            .await
            .expect("locks")
        {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), waited)
        .await
        .expect("naming a manager takes the admin lock");
    held.commit().await.expect("commit");
}

#[sqlx::test]
async fn naming_a_manager_waits_for_the_admin_lock(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let by = w.cloud.by(root);
    let held = holding_the_admin_lock(&w.db).await;

    let named =
        w.cloud
            .app_rights
            .name_plugin_manager(&by, UNKNOWN_RESOURCE, Principal::User(root));
    let (found, ()) = tokio::join!(named, commit_once_waited_for(&w.db, held));

    assert!(matches!(found, Err(Error::NotFound)), "{found:?}");
}

#[sqlx::test]
async fn somebody_who_loses_the_role_meanwhile_names_no_manager(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    site_admin(&w, "other").await;
    let by = w.cloud.by(root);
    let mut held = holding_the_admin_lock(&w.db).await;
    sqlx::query("UPDATE users SET is_admin = FALSE WHERE id = $1")
        .bind(root)
        .execute(&mut *held)
        .await
        .expect("demoted");

    let named =
        w.cloud
            .app_rights
            .name_plugin_manager(&by, UNKNOWN_RESOURCE, Principal::User(root));
    let (found, ()) = tokio::join!(named, commit_once_waited_for(&w.db, held));

    assert!(matches!(found, Err(Error::Forbidden)), "{found:?}");
}
