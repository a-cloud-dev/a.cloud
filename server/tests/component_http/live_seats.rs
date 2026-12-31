use std::time::Duration;

use acloud_core::Cloud;
use app::testing::{every_free_seat, seats_in_use};
use serde_json::json;
use tokio::time::{sleep, timeout};

use crate::component_http::live::{Editing, Page, editing};

const AT_ONCE: Duration = Duration::from_secs(20);
const WITH_THE_NEXT_ROUND: Duration = Duration::from_secs(25);

async fn sit_at(seats: &impl AsyncFn() -> usize, count: usize, within: Duration) -> bool {
    let reached = async {
        while seats().await != count {
            sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(within, reached).await.is_ok()
}

async fn hears_nothing_of(page: &mut Page, editing: &Editing, writer: &str) {
    editing.type_in(writer, 0, "after").await;
    let heard = timeout(Duration::from_secs(2), page.any(&["ops", "closed"])).await;
    assert!(heard.is_err(), "who left still hears {heard:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn who_leaves_a_room_hears_nothing_more_and_makes_room() {
    let editing = editing().await;
    let node = editing.world.database.process().await;
    let seats = seats_in_use(&node).await;
    let router = node.into_router();
    let mut leaves = editing.open(&router).await;
    let mut stays = editing.open(&router).await;
    let member = editing.join(&mut leaves).await;
    let writer = editing.join(&mut stays).await;
    assert_eq!(seats().await, 2);

    let left = editing.post("leave", json!({ "member": member })).await;

    assert_eq!(left.0, 204);
    assert!(sit_at(&seats, 1, AT_ONCE).await, "the seat is kept");
    hears_nothing_of(&mut leaves, &editing, &writer).await;
    let back = editing.join(&mut leaves).await;
    assert_ne!(back, member);
    assert_eq!(seats().await, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_seat_that_expired_unheard_is_given_up_and_the_page_is_asked() {
    let editing = editing().await;
    let node = editing.world.database.process().await;
    let seats = seats_in_use(&node).await;
    let router = node.into_router();
    let mut lost = editing.open(&router).await;
    let mut stays = editing.open(&router).await;
    let member = editing.join(&mut lost).await;
    let writer = editing.join(&mut stays).await;
    let cloud = editing.world.app.resolve::<Cloud>().await;

    let gone = acloud_platform::testing::live::forget_member(&cloud.owner, &member).await;

    gone.expect("a lost seat");
    assert!(
        sit_at(&seats, 1, WITH_THE_NEXT_ROUND).await,
        "the seat is kept"
    );
    lost.message("ask").await;
    hears_nothing_of(&mut lost, &editing, &writer).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_room_seeded_again_keeps_the_seat_it_has() {
    let editing = editing().await;
    let node = editing.world.database.process().await;
    let seats = seats_in_use(&node).await;
    let router = node.into_router();
    let mut page = editing.open(&router).await;
    let member = editing.join(&mut page).await;
    let live = editing
        .world
        .app
        .resolve::<acloud_platform::LiveFeeds>()
        .await;
    let person = editing.world.member.user.id;

    let seeded = live.rooms.seed(&editing.at(), person, "start").await;

    assert!(seeded.expect("seeded"));
    assert_eq!(page.message("joined").await["member"], member);
    assert_eq!(seats().await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_room_seeded_again_keeps_its_seat_on_a_full_server() {
    let editing = editing().await;
    let node = editing.world.database.process().await;
    let seats = seats_in_use(&node).await;
    let take_the_rest = every_free_seat(&node).await;
    let router = node.into_router();
    let mut page = editing.open(&router).await;
    let member = editing.join(&mut page).await;
    assert_eq!(seats().await, 1);
    let _taken = take_the_rest().await;
    let live = editing
        .world
        .app
        .resolve::<acloud_platform::LiveFeeds>()
        .await;
    let person = editing.world.member.user.id;

    let seeded = live.rooms.seed(&editing.at(), person, "start").await;

    assert!(seeded.expect("seeded"));
    let told = page.any(&["joined", "closed"]).await;
    assert_eq!([&told["t"], &told["member"]], ["joined", member.as_str()]);
}

const STREAMS_OF_PERSON: usize = 64;

#[tokio::test(flavor = "multi_thread")]
async fn one_window_too_many_is_told_to_come_later_and_a_closed_one_makes_room() {
    let editing = editing().await;
    let router = editing.world.database.process().await.into_router();
    let mut open = Vec::new();
    for _ in 0..STREAMS_OF_PERSON {
        open.push(editing.open(&router).await);
    }

    let mut one_more = editing.open_unnamed(&router, &editing.watching).await;

    let said = one_more.rest().await.expect("the stream goes on");
    assert!(said.contains("event: later"), "{said}");
    assert!(said.contains("\"isBusy\":true"), "{said}");
    open.pop();
    let mut now = timeout(AT_ONCE, async {
        loop {
            let mut page = editing.open_unnamed(&router, &editing.watching).await;
            if let Some(name) = page.welcomed().await {
                page.name = name;
                break page;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("room for one more");
    editing.join(&mut now).await;
}
