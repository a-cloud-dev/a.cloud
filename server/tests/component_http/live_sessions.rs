use std::time::{Duration, Instant};

use acloud_core::Cloud;
use acloud_platform::testing::live::lose_room_notices;
use laravel::testing::prelude::*;
use serde_json::json;
use tokio::time::{sleep, timeout};

use crate::component_http::clock::mute;
use crate::component_http::live::{Editing, PLUGIN, Page, editing};
use crate::component_http::part_client::WITHDRAWN;

async fn is_ended_in_time(mut page: Page) {
    let since = Instant::now();
    let closed = timeout(WITHDRAWN, page.message("closed")).await;
    assert_eq!(closed.expect("told in time")["reason"], "revoked");
    assert!(page.ends().await, "the stream goes on");
    assert!(since.elapsed() < WITHDRAWN, "{:?}", since.elapsed());
}

async fn sessions(editing: &Editing) -> Vec<i64> {
    let cloud = editing.world.app.resolve::<Cloud>().await;
    let person = editing.world.member.user.id;
    let found = cloud.identity.sessions.list(person).await;
    found.expect("sessions").iter().map(|one| one.id).collect()
}

async fn end(editing: &Editing, session: i64) {
    let cloud = editing.world.app.resolve::<Cloud>().await;
    let person = editing.world.member.user.id;
    let ended = cloud.identity.sessions.end(person, session).await;
    ended.expect("ended");
}

async fn open_and_name(editing: &Editing, router: &axum::Router) -> (Page, i64) {
    let before = sessions(editing).await;
    let page = editing.open(router).await;
    let after = sessions(editing).await;
    let own = after.into_iter().find(|id| !before.contains(id));
    (page, own.expect("its session"))
}

async fn a_session_ended_elsewhere(unheard: bool) {
    let editing = editing().await;
    if unheard {
        mute(&editing.world.app).await;
    }
    let router = editing.world.database.process().await.into_router();
    let (mut page, own) = open_and_name(&editing, &router).await;
    let mut stays = editing.open(&router).await;
    editing.join(&mut page).await;
    let writer = editing.join(&mut stays).await;

    end(&editing, own).await;

    is_ended_in_time(page).await;
    editing.type_in(&writer, 0, "on").await;
    let told = stays.any(&["closed", "ops"]).await;
    assert_eq!(told["t"], "ops", "another session of the person ended");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stream_ends_with_its_session() {
    a_session_ended_elsewhere(false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_ends_a_stream_with_its_session() {
    a_session_ended_elsewhere(true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_without_a_room_stops_watching_with_its_session() {
    let editing = editing().await;
    let router = editing.world.database.process().await.into_router();
    let mut page = editing.open(&router).await;
    let cloud = editing.world.app.resolve::<Cloud>().await;
    let person = editing.world.member.user.id;

    let since = Instant::now();
    let ended = cloud.identity.sessions.end_others(person, None).await;
    ended.expect("ended");

    assert!(page.ends().await, "the stream goes on");
    assert!(since.elapsed() < WITHDRAWN, "{:?}", since.elapsed());
}

async fn a_narrowed_network(unheard: bool) {
    let mut editing = editing().await;
    editing.zone = "vpn";
    if unheard {
        mute(&editing.world.app).await;
    }
    let policy = json!({"policies": [{
        "targetKind": "plugin", "targetId": PLUGIN, "minZoneId": "vpn", "outsideUi": "lock",
        "maskMetadata": false, "allowCrossZoneWriteOnly": false,
    }]});
    editing.administer("/admin/network/policies", policy).await;
    let router = editing.world.database.process().await.into_router();
    let mut page = editing.open(&router).await;
    editing.join(&mut page).await;

    let zones = json!({"zones": [
        {"id": "public", "label": "Public", "rank": 0, "cidrs": [], "proxyHeaderValue": "public"},
        {"id": "vpn", "label": "VPN", "rank": 10, "cidrs": ["10.8.0.0/24"],
         "proxyHeaderValue": "elsewhere"},
        {"id": "admin", "label": "Admin", "rank": 20, "cidrs": ["10.9.0.0/24"],
         "proxyHeaderValue": "admin"},
    ]});
    editing.administer("/admin/network/zones", zones).await;

    is_ended_in_time(page).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stream_ends_when_its_address_is_no_longer_in_the_network() {
    a_narrowed_network(false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_ends_a_stream_outside_the_network() {
    a_narrowed_network(true).await;
}

const TYPED: usize = 60;

async fn typed_a_lot(editing: &Editing, stays: &mut Page, writer: &str) {
    for number in 0..TYPED {
        let after = i64::try_from(number).expect("a version");
        editing.type_in(writer, after, "open").await;
        stays.message("ops").await;
    }
}

async fn missed_a_lot(editing: &Editing, stays: &mut Page, _: &str) {
    let cloud = editing.world.app.resolve::<Cloud>().await;
    for _ in 0..TYPED {
        let lost = lose_room_notices(&cloud.owner).await;
        lost.expect("a gap in the notices");
        stays.message("presence").await;
    }
}

async fn a_page_that_reads_nothing(
    fill: impl AsyncFn(&Editing, &mut Page, &str),
    withdraw: impl AsyncFn(&Editing),
) {
    let editing = editing().await;
    let router = editing.world.database.process().await.into_router();
    let mut stuck = editing.open(&router).await;
    let mut stays = editing.open(&router).await;
    let member = editing.join(&mut stuck).await;
    let writer = editing.join(&mut stays).await;
    fill(&editing, &mut stays, &writer).await;

    withdraw(&editing).await;

    let live = editing
        .world
        .app
        .resolve::<acloud_platform::LiveFeeds>()
        .await;
    let at = editing.at();
    let is_seated = async || {
        let roster = live.rooms.roster(&at).await.expect("a roster");
        roster.iter().any(|one| one.member == member)
    };
    let left = async {
        while is_seated().await {
            sleep(Duration::from_millis(50)).await;
        }
    };
    assert!(timeout(WITHDRAWN, left).await.is_ok(), "still in the room");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_that_reads_nothing_leaves_with_its_session() {
    a_page_that_reads_nothing(typed_a_lot, async |editing| {
        let cloud = editing.world.app.resolve::<Cloud>().await;
        let person = editing.world.member.user.id;
        let ended = cloud.identity.sessions.end_others(person, None).await;
        ended.expect("ended");
    })
    .await;
}

async fn withdraw_the_file(editing: &Editing) {
    let path = format!("/account/app-files/{PLUGIN}/{}", editing.node);
    let taken = editing.world.app.delete(path);
    let taken = taken.acting_as(&editing.world.member);
    taken.header("x-acloud-zone", "admin").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_that_reads_nothing_leaves_a_room_that_was_withdrawn() {
    a_page_that_reads_nothing(typed_a_lot, withdraw_the_file).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_that_reads_nothing_after_a_gap_leaves_a_room_that_was_withdrawn() {
    a_page_that_reads_nothing(missed_a_lot, withdraw_the_file).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_room_of_a_file_ends_where_files_may_not_be_opened() {
    let mut editing = editing().await;
    editing.zone = "vpn";
    let router = editing.world.database.process().await.into_router();
    let mut page = editing.open(&router).await;
    editing.join(&mut page).await;

    let policy = json!({"policies": [{
        "targetKind": "app", "targetId": "files", "minZoneId": "admin", "outsideUi": "lock",
        "maskMetadata": false, "allowCrossZoneWriteOnly": false,
    }]});
    editing.administer("/admin/network/policies", policy).await;

    let closed = page.message("closed").await;
    assert_eq!(closed["reason"], "revoked");
    let room = &editing.room;
    let body = json!({ "stream": page.name, "digest": editing.digest, "after": null });
    let outside = editing
        .world
        .app
        .post(format!("/apps/{PLUGIN}/live/{room}/join"))
        .acting_as(&editing.world.member)
        .header("x-acloud-zone", "public")
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .json(body)
        .await;
    assert_eq!(outside.status().as_u16(), 403);
}
