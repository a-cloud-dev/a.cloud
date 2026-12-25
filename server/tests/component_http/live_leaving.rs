use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::component_http::live::{Page, editing};

const LONG_BEFORE_IT_EXPIRES: Duration = Duration::from_secs(20);

async fn members(page: &mut Page, count: usize) -> Vec<Value> {
    loop {
        let heard = page.message("presence").await;
        let members = heard["members"].as_array().expect("members");
        if members.len() == count {
            return members.clone();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_window_leaves_the_room_at_once() {
    let editing = editing().await;
    let router = editing.world.database.process().await.into_router();
    let mut stays = editing.open(&router).await;
    let mut closes = editing.open(&router).await;
    let kept = editing.join(&mut stays).await;
    editing.join(&mut closes).await;
    members(&mut stays, 2).await;

    let closed = Instant::now();
    drop(closes);
    let left = members(&mut stays, 1).await;

    assert!(
        closed.elapsed() < LONG_BEFORE_IT_EXPIRES,
        "{:?}",
        closed.elapsed()
    );
    assert_eq!(left[0]["member"], kept);
}

const LOST_WITHIN: Duration = Duration::from_secs(70);

#[tokio::test(flavor = "multi_thread")]
async fn a_window_that_no_longer_answers_loses_its_seat_and_one_that_does_keeps_it() {
    let editing = editing().await;
    let router = editing.world.database.process().await.into_router();
    let mut stays = editing.open(&router).await;
    let mut silent = editing.open(&router).await;
    let kept = editing.join(&mut stays).await;
    let lost = editing.join(&mut silent).await;
    members(&mut stays, 2).await;

    let since = Instant::now();
    let left = loop {
        let heard = stays.any(&["ask", "presence"]).await;
        if heard["t"] == "ask" {
            let alive = json!({ "member": kept });
            assert_eq!(editing.post("presence", alive).await.0, 204);
        } else if heard["members"].as_array().expect("members").len() == 1 {
            break heard;
        }
    };

    assert!(since.elapsed() < LOST_WITHIN, "{:?}", since.elapsed());
    assert_eq!(left["members"][0]["member"], kept);
    let late = json!({ "member": lost });
    assert_eq!(editing.post("presence", late).await.0, 410);
}
