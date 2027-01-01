use acloud_base::Error;
use acloud_core::iam::By;
use acloud_core::testing::leaving::erase_expired;
use acloud_core::users::deletion::Fate;
use acloud_core::users::expiry::expiry_cutoff;
use sqlx::PgPool;

use crate::common::*;

const TEST: By<'static> = By::System("test");

async fn admin(w: &World) -> i64 {
    let id = user(w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    id
}

const HOUR: i64 = 3600;

async fn deleted_for(w: &World, name: &str, seconds: i64) -> i64 {
    let id = user(w, name).await;
    w.cloud
        .users
        .remove(&TEST, id, Fate::Keep, 30)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET deleted_at = deleted_at - $2 WHERE id = $1")
        .bind(id)
        .bind(seconds)
        .execute(&w.db)
        .await
        .unwrap();
    id
}

async fn purge_entries(w: &World) -> Vec<(Option<i64>, String, String)> {
    sqlx::query_as(
        "SELECT actor_id, object_label, details->>'reason' FROM audit_events \
         WHERE action = 'admin.user.purge' ORDER BY id",
    )
    .fetch_all(&w.db)
    .await
    .unwrap()
}

#[sqlx::test]
async fn an_account_restored_after_it_was_selected_is_not_erased(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let back = deleted_for(&w, "back", 31 * 24 * HOUR).await;
    let cutoff = expiry_cutoff(30);
    assert_eq!(w.cloud.users.expired(cutoff).await.unwrap(), [back]);

    w.cloud.users.restore(&TEST, back).await.unwrap();

    assert!(matches!(
        w.cloud.users.begin_one_expired(back, cutoff).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud.users.purge(&TEST, back).await,
        Err(Error::NotFound)
    ));
    assert!(w.cloud.users.find(back).await.is_ok());
    assert!(purge_entries(&w).await.is_empty());
}

#[sqlx::test]
async fn an_account_deleted_again_after_it_was_selected_waits_for_a_new_period(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let back = deleted_for(&w, "back", 31 * 24 * HOUR).await;
    let cutoff = expiry_cutoff(30);
    w.cloud.users.restore(&TEST, back).await.unwrap();
    w.cloud
        .users
        .remove(&TEST, back, Fate::Keep, 30)
        .await
        .unwrap();

    assert!(matches!(
        w.cloud.users.begin_one_expired(back, cutoff).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn no_retention_value_shortens_the_period_below_one_day(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let young = deleted_for(&w, "young", 23 * HOUR).await;

    for days in [i64::MIN, -1, 0, 1, i64::MAX] {
        let erased = erase_expired(&w.cloud.users, days).await.unwrap();
        assert_eq!(erased, 0, "{days}");
    }
    assert!(w.cloud.users.find(young).await.is_ok());

    let old = deleted_for(&w, "old", 25 * HOUR).await;
    assert_eq!(erase_expired(&w.cloud.users, 0).await.unwrap(), 1);
    assert!(w.cloud.users.find(old).await.is_err());
    assert!(w.cloud.users.find(young).await.is_ok());
}

#[sqlx::test]
async fn each_account_erased_at_the_end_of_the_period_is_recorded(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    deleted_for(&w, "first", 32 * 24 * HOUR).await;
    deleted_for(&w, "second", 31 * 24 * HOUR).await;

    assert_eq!(erase_expired(&w.cloud.users, 30).await.unwrap(), 2);

    let reason = "retention period ended".to_owned();
    assert_eq!(
        purge_entries(&w).await,
        [
            (None, "first".to_owned(), reason.clone()),
            (None, "second".to_owned(), reason),
        ]
    );
}
