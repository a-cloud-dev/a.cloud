use std::time::{Duration, Instant};

use serde_json::Value;

use crate::component_http::live::{Page, editing};

const PROMISED: Duration = Duration::from_secs(2);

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

    assert!(closed.elapsed() < PROMISED, "{:?}", closed.elapsed());
    assert_eq!(left[0]["member"], kept);
}
