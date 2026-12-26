use acloud_base::{Attempts, Error};
use sqlx::PgPool;

use crate::common::*;

const CODES: Attempts = Attempts::new(1, 15 * 60);
const LINKS: Attempts = Attempts::new(1, 60);

async fn age(w: &World, seconds: i64) {
    sqlx::query("UPDATE login_attempts SET started = started - $1")
        .bind(seconds)
        .execute(&w.db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn cleaning_up_keeps_what_a_long_window_still_counts(db: PgPool) {
    let w = world(db);
    CODES.count(&w.cloud.base, "2fa|1").await.unwrap();
    age(&w, 10 * 60).await;

    Attempts::clean_up(&w.cloud.base).await.unwrap();

    let again = CODES.count(&w.cloud.base, "2fa|1").await;
    assert!(matches!(again, Err(Error::Throttled)));
}

#[sqlx::test]
async fn attempts_of_the_day_before_are_forgotten(db: PgPool) {
    let w = world(db);
    LINKS.count(&w.cloud.base, "link|1").await.unwrap();
    age(&w, 24 * 60 * 60).await;

    Attempts::clean_up(&w.cloud.base).await.unwrap();

    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM login_attempts")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(kept, 0);
}
