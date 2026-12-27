use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::http::StatusCode;
use http_body_util::BodyExt;
use sqlx::PgPool;

use crate::common::{Harness, basic, files};

const BIG: usize = 24 * 1024 * 1024;
const DOWNLOADS: usize = 32;
const FRAMES_EACH: usize = 14;
const AT_ONCE: Duration = Duration::from_millis(200);
const PATIENCE: Duration = Duration::from_secs(10);
const PART_OF_ALL: usize = 16 * 1024 * 1024;

async fn held(mut body: Body) -> (Body, Vec<Bytes>) {
    let mut kept = Vec::new();
    while kept.len() < FRAMES_EACH
        && let Ok(Some(frame)) = tokio::time::timeout(AT_ONCE, body.frame()).await
    {
        kept.extend(frame.unwrap().into_data());
    }
    (body, kept)
}

async fn taken(mut body: Body) -> usize {
    let mut bytes = 0;
    while let Some(frame) = body.frame().await {
        bytes += frame.unwrap().into_data().unwrap_or_default().len();
    }
    bytes
}

#[sqlx::test(migrations = "../core/migrations")]
async fn many_slow_downloads_of_one_person_leave_room_for_others(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (_, secret) = harness.second_user("bob").await;
    let bob = basic("bob", &secret);
    let big = vec![b'x'; BIG];
    let stored = harness
        .send("PUT", &files("big.bin"), &[], big.clone())
        .await;
    assert_eq!(stored.status, StatusCode::CREATED);
    let theirs = "/remote.php/dav/files/bob/big.bin";
    let stored = harness.send_with(Some(&bob), "PUT", theirs, &[], big).await;
    assert_eq!(stored.status, StatusCode::CREATED);

    let mut slow = tokio::task::JoinSet::new();
    for _ in 0..DOWNLOADS {
        let answer = harness.open(&harness.auth(), &files("big.bin")).await;
        assert_eq!(answer.status(), StatusCode::OK);
        slow.spawn(held(answer.into_body()));
    }
    let slow = slow.join_all().await;
    let kept: usize = slow.iter().flat_map(|(_, kept)| kept).map(Bytes::len).sum();

    let quick = harness.open(&bob, theirs).await;
    let arrived = tokio::time::timeout(PATIENCE, taken(quick.into_body())).await;

    assert_eq!(arrived, Ok(BIG), "{kept} bytes are held");
    assert!(kept <= PART_OF_ALL, "{kept} bytes are held");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_person_with_many_paused_downloads_still_gets_the_next(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let body = vec![b'x'; BIG];
    let stored = harness.send("PUT", &files("big.bin"), &[], body).await;
    assert_eq!(stored.status, StatusCode::CREATED);
    let mut paused = Vec::new();
    for _ in 1..DOWNLOADS {
        let answer = harness.open(&harness.auth(), &files("big.bin")).await;
        assert_eq!(answer.status(), StatusCode::OK);
        let mut body = answer.into_body();
        let mut last = None;
        for _ in 0..5 {
            last = body.frame().await;
        }
        paused.push((body, last));
    }

    let next = harness.open(&harness.auth(), &files("big.bin")).await;
    let arrived = tokio::time::timeout(PATIENCE, taken(next.into_body())).await;

    assert_eq!(arrived, Ok(BIG), "beside {} paused ones", paused.len());
}
