use std::time::{Duration, Instant};

use laravel::testing::prelude::*;

use crate::component_http::live::{Editing, Page, following};

const QUIET: Duration = Duration::from_millis(600);
const SOON: Duration = Duration::from_secs(20);

async fn touch(editing: &Editing, id: &str) {
    touch_path(editing, &format!("touch/{id}")).await;
}

async fn touch_path(editing: &Editing, path: &str) {
    let world = &editing.world;
    let response = world
        .app
        .post(format!("/apps/gallery/{path}"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .json(serde_json::json!({}))
        .await;
    let status = response.status().as_u16();
    assert!(status < 400, "{status}: {}", response.text());
}

async fn loads(page: &mut Page) -> usize {
    let mut loads = 0;
    while page.loads_again(QUIET).await {
        loads += 1;
    }
    loads
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_is_on_the_page_at_once_and_a_burst_loads_it_a_few_times() {
    let editing = following().await;
    let router = editing.world.database.process().await.into_router();
    let mut page = editing.open(&router).await;
    touch(&editing, "1").await;
    assert!(page.loads_again(SOON).await);
    loads(&mut page).await;

    let began = Instant::now();
    let touching = async {
        for index in 0..50 {
            tokio::time::sleep_until((began + Duration::from_millis(20) * index).into()).await;
            touch(&editing, "1").await;
        }
        began.elapsed()
    };
    let (took, during) = tokio::join!(touching, loads(&mut page));
    let loaded = during + loads(&mut page).await;
    touch_path(&editing, "touch-all").await;
    assert!(page.loads_again(SOON).await);
    assert_eq!(loads(&mut page).await, 0, "many things said at once");

    let windows = usize::try_from(took.as_millis() / 200).unwrap_or(usize::MAX);

    assert!((1..=windows + 2).contains(&loaded), "{loaded} in {took:?}");
}
