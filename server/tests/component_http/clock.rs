use std::time::{Duration, Instant};

use acloud_core::Cloud;
use acloud_core::testing::rights::{mute_notifications, stall_rights};
use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, copy, sink};
use tokio::net::TcpListener;

use crate::component_http::live::{Editing, PLUGIN, Page, editing};
use crate::component_http::part_client::{SCANNER, SECOND, Site, WITHDRAWN};

const A_SHORT_STALL: Duration = Duration::from_secs(2);
pub(super) const A_LONG_STALL: Duration = Duration::from_secs(12);
const NO_BUS: &[(&str, &str)] = &[];

async fn silent_nats() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move { copy(&mut stream.take(u64::MAX), &mut sink()).await });
        }
    });
    format!("nats://{address}")
}

pub(super) async fn mute(node: &Application) {
    let cloud = node.resolve::<Cloud>().await;
    mute_notifications(&cloud.owner).await.expect("silence");
}

pub(super) async fn stall(node: &Application, lasting: Duration) {
    let cloud = node.resolve::<Cloud>().await;
    let stalled = stall_rights(cloud.owner.clone(), lasting).await;
    stalled.expect("a stalled database");
}

async fn in_a_room(editing: &Editing, bus: &[(&str, &str)]) -> (Page, String) {
    let router = editing.world.database.node(bus).await.into_router();
    let mut page = editing.open(&router).await;
    let member = editing.join(&mut page).await;
    (page, member)
}

async fn is_told_in_time(page: &mut Page) {
    let since = Instant::now();
    let closed = page.message("closed").await;
    assert_eq!(closed["reason"], "revoked");
    assert!(since.elapsed() < WITHDRAWN, "{:?}", since.elapsed());
}

async fn is_let_go_in_time(page: &mut Page) -> Value {
    let since = Instant::now();
    let said = page.rest().await.expect("the stream goes on");
    assert!(since.elapsed() < WITHDRAWN, "{:?}", since.elapsed());
    assert!(!said.contains("revoked"), "taken for a refusal: {said}");
    let (_, later) = said.split_once("event: later").expect("no word of later");
    let told = later.lines().find_map(|line| line.strip_prefix("data: "));
    serde_json::from_str(told.expect("an address")).expect("words for a page")
}

async fn a_room_unheard(bus: &[(&str, &str)]) {
    let editing = editing().await;
    mute(&editing.world.app).await;
    let (mut page, _) = in_a_room(&editing, bus).await;

    let node = editing.node;
    editing
        .world
        .app
        .delete(format!("/account/app-files/{PLUGIN}/{node}"))
        .acting_as(&editing.world.member)
        .header("x-acloud-zone", "admin")
        .await;

    is_told_in_time(&mut page).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_closes_a_room_in_time() {
    a_room_unheard(NO_BUS).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_closes_a_room_in_time_with_nats() {
    let address = silent_nats().await;
    a_room_unheard(&[("EVENT_BUS_URL", &address)]).await;
}

async fn a_room_without_a_database(bus: &[(&str, &str)]) {
    let editing = editing().await;
    let router = editing.world.database.node(bus).await.into_router();
    let mut page = editing.open(&router).await;
    editing.join(&mut page).await;

    stall(&editing.world.app, A_LONG_STALL).await;

    let later = is_let_go_in_time(&mut page).await;
    assert_eq!(later["isBusy"], false);
    tokio::time::sleep(A_LONG_STALL).await;
    let address = later["url"].as_str().expect("an address");
    let mut back = editing.open_at(&router, address).await;
    editing.join(&mut back).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_without_a_database_lets_a_page_go_in_time_and_not_as_refused() {
    a_room_without_a_database(NO_BUS).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_without_a_database_lets_a_page_go_in_time_and_not_as_refused_with_nats() {
    let address = silent_nats().await;
    a_room_without_a_database(&[("EVENT_BUS_URL", &address)]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_short_stall_closes_no_room() {
    let editing = editing().await;
    let (mut page, member) = in_a_room(&editing, NO_BUS).await;

    stall(&editing.world.app, A_SHORT_STALL).await;
    tokio::time::sleep(A_SHORT_STALL + WITHDRAWN).await;

    assert_eq!(editing.type_in(&member, 0, "on").await["outcome"], "stored");
    let told = page.any(&["closed", "ops"]).await;
    assert_eq!(told["t"], "ops", "{told}");
}

async fn a_port_unheard(bus: &[(&str, &str)]) {
    let site = Site::open("none").await;
    mute(&site.world.app).await;
    let _second = site.second_node_with(bus).await;
    let mut client = site.connect(SECOND).await;

    let grant = json!({"plugin": SCANNER, "capability": "inbound-plain",
        "resource": site.port.to_string(), "granted": false});
    site.send("PUT", "/admin/plugins/components/grants", grant)
        .await;

    assert!(client.is_closed_within(WITHDRAWN).await);
    assert!(site.is_shut(SECOND).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_closes_a_port_in_time() {
    a_port_unheard(NO_BUS).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_closes_a_port_in_time_with_nats() {
    let address = silent_nats().await;
    a_port_unheard(&[("EVENT_BUS_URL", &address)]).await;
}

async fn a_port_without_a_database(bus: &[(&str, &str)]) {
    let site = Site::open("none").await;
    let _second = site.second_node_with(bus).await;
    let mut client = site.connect(SECOND).await;

    stall(&site.world.app, A_LONG_STALL).await;

    assert!(client.is_closed_within(WITHDRAWN).await);
    assert!(site.is_shut(SECOND).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_without_a_database_closes_a_port_in_time() {
    a_port_without_a_database(NO_BUS).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_without_a_database_closes_a_port_in_time_with_nats() {
    let address = silent_nats().await;
    a_port_without_a_database(&[("EVENT_BUS_URL", &address)]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_short_stall_closes_no_port() {
    let site = Site::open("none").await;
    let _second = site.second_node().await;
    let mut client = site.connect(SECOND).await;

    stall(&site.world.app, A_SHORT_STALL).await;
    tokio::time::sleep(A_SHORT_STALL + WITHDRAWN).await;

    assert_eq!(client.ask("echo on").await, "on");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_closes_a_port_outside_the_network() {
    let site = Site::open("none").await;
    let zones = |office: &str| {
        json!({"zones": [
            {"id": "public", "label": "Public", "rank": 0, "cidrs": [],
             "proxyHeaderValue": "public"},
            {"id": "office", "label": "Office", "rank": 10, "cidrs": [office],
             "proxyHeaderValue": "office"},
            {"id": "admin", "label": "Admin", "rank": 20, "cidrs": ["10.9.0.0/24"],
             "proxyHeaderValue": "admin"},
        ]})
    };
    let path = "/admin/network/zones";
    site.send("PUT", path, zones("::1/128")).await;
    let policies = json!({"policies": [{
        "targetKind": "plugin", "targetId": SCANNER, "minZoneId": "office", "outsideUi": "lock",
        "maskMetadata": false, "allowCrossZoneWriteOnly": false,
    }]});
    site.send("PUT", "/admin/network/policies", policies).await;
    mute(&site.world.app).await;
    let _second = site.second_node().await;
    let mut client = site.connect(SECOND).await;
    assert_eq!(client.ask("echo on").await, "on");

    site.send("PUT", path, zones("10.8.0.0/24")).await;

    assert!(client.is_closed_within(WITHDRAWN).await);
}
