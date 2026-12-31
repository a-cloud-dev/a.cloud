use acloud_core::testing::clock::an_hour_behind_this_server;
use acloud_search::testing::{claim, fail};
use sqlx::PgPool;

use crate::kit::*;
use crate::outbox::pending;

async fn one_job(w: &World) {
    let alice = user(w, "alice").await;
    let root = root_id(w, alice).await;
    sqlx::query("DELETE FROM search_outbox")
        .execute(&w.db)
        .await
        .unwrap();
    file(w, alice, root, "one.txt", "one").await;
    sqlx::query("UPDATE search_outbox SET run_after = 0")
        .execute(&w.db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn a_server_with_a_fast_clock_leaves_claimed_jobs_to_their_worker(db: PgPool) {
    one_job(&world(db.clone())).await;
    let late = world(an_hour_behind_this_server(&db).await.unwrap());
    sqlx::query(
        "UPDATE search_outbox SET claimed_by = 'other', claimed_at = extract(epoch FROM now())",
    )
    .execute(&late.db)
    .await
    .unwrap();

    let taken = claim(&late.cloud.base, "fast", 10).await.unwrap();

    assert!(taken.is_empty(), "{taken:?}");
}

#[sqlx::test]
async fn who_lost_the_claim_on_a_job_settles_nothing(db: PgPool) {
    let w = world(db);
    one_job(&w).await;
    let lost = claim(&w.cloud.base, "slow", 10).await.unwrap();
    sqlx::query("UPDATE search_outbox SET claimed_by = 'other'")
        .execute(&w.db)
        .await
        .unwrap();

    fail(&w.cloud.base, &lost[0], "late").await.unwrap();

    assert_eq!(pending(&w).await, 0);
}

#[sqlx::test]
async fn jobs_of_a_server_that_is_gone_are_taken_over_at_once(db: PgPool) {
    let w = world(db);
    one_job(&w).await;
    assert_eq!(
        claim(&w.cloud.base, "server-one", 10).await.unwrap().len(),
        1
    );

    let gone = ["server-one".to_owned()];
    let mut c = w.db.acquire().await.unwrap();
    acloud_search::release(&mut c, &gone).await.unwrap();

    let taken = claim(&w.cloud.base, "server-two", 10).await.unwrap();
    assert_eq!(taken.len(), 1);
}
