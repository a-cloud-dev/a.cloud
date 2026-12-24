use std::sync::Arc;

use acloud_core::Cloud;
use acloud_core::capabilities::{Capabilities, Invocation, Principal};
use acloud_core::identity::AuditFilter;
use acloud_matrix::Matrix;
use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

const PAGE: &str = r#"{"name":"Talk","icon":"folder","nav":[]}"#;
const LIVEKIT: [(&str, &str); 3] = [
    ("LIVEKIT_URL", "wss://meet.example.test"),
    ("LIVEKIT_API_KEY", "key"),
    ("LIVEKIT_API_SECRET", "0123456789abcdef0123456789abcdef"),
];

fn app(id: &'static str, scopes: &'static str) -> Release {
    let mut release = release(id, "1.0.0", Fixture::Gallery);
    release.scopes = scopes;
    release.assets.push(("page/page.js", b"export {}".to_vec()));
    release.assets.push(("page/page.json", PAGE.into()));
    release
}

fn invocation(account: &Account) -> Invocation {
    Invocation {
        scope: "main".into(),
        generation: 1,
        tenant: "main".into(),
        plugin: "talk".into(),
        digest: "test".into(),
        principal: Principal::User(account.user.id),
    }
}

async fn chat(world: &World) -> Capabilities {
    let cloud = world.app.resolve::<Cloud>().await;
    let matrix = world.app.resolve::<Matrix>().await;
    let server = Arc::new((*matrix).clone());
    Capabilities::new(cloud.db.clone())
        .with_chat(cloud.chat.clone(), Some(server))
        .with_calls(true)
}

async fn join(world: &World, account: &Account, plugin: &str, room: &str) -> (u16, Value) {
    let response = world
        .app
        .post(format!("/plugin-calls/{plugin}"))
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .json(json!({ "room": room, "to": "/room" }))
        .await;
    let body = serde_json::from_str(&response.text()).unwrap_or_default();
    (response.status().as_u16(), body)
}

async fn rung(world: &World, account: &Account) -> Vec<String> {
    let cloud = world.app.resolve::<Cloud>().await;
    let list = cloud.notifications.list(account.user.id, 20, None).await;
    let calls = list.expect("the bell").into_iter();
    calls
        .filter(|item| item.kind == "call")
        .filter_map(|item| item.href)
        .collect()
}

async fn asset_version(world: &World, plugin: &str) -> String {
    let response = world
        .app
        .get(format!("/apps/{plugin}"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    let text = response.text();
    let version = text.split_once(r#""version":""#).map(|(_, rest)| rest);
    let version = version.and_then(|rest| rest.split_once('"'));
    version
        .map(|(found, _)| found.to_owned())
        .unwrap_or_default()
}

async fn page_headers(world: &World, plugin: &str, document: &str) -> (u16, String) {
    let request = world
        .app
        .get(format!("/apps/{plugin}"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin");
    let response = match document {
        "" => request.await,
        kept => {
            let version = asset_version(world, plugin).await;
            request
                .header("x-inertia-version", version)
                .header("x-inertia", "true")
                .header("x-page-media", kept)
                .await
        }
    };
    let policy = response.headers().get("content-security-policy");
    let policy = policy.and_then(|value| value.to_str().ok());
    (
        response.status().as_u16(),
        policy.unwrap_or_default().to_owned(),
    )
}

async fn only_pages_of_the_approved_app_may_use_media(world: &World) {
    let talk = page_headers(world, "talk", "").await.1;
    let plain = page_headers(world, "plain", "").await.1;
    assert!(talk.contains("wss://meet.example.test"), "{talk}");
    assert!(!plain.contains("meet.example.test"), "{plain}");
    assert_eq!(page_headers(world, "plain", "on").await.0, 409);
    assert_eq!(page_headers(world, "plain", "kept").await.0, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_is_joined_from_an_approved_app_rings_once_and_loosens_only_its_pages() {
    let world = World::configured(&LIVEKIT).await;
    let shelf = Shelf::open().await;
    shelf.publish(&[
        app("talk", r#""acloud:platform/calls""#),
        app("plain", r#""acloud:platform/config""#),
    ]);
    world.subscribe(&shelf).await;
    world.take_offer("talk").await;
    world.take_offer("plain").await;
    let port = chat(&world).await;
    let other = [world.admin.user.id.to_string()];
    let room = port
        .chat_create(&invocation(&world.member), "", &other, true, "direct")
        .await
        .expect("a direct room");

    only_pages_of_the_approved_app_may_use_media(&world).await;

    assert_eq!(join(&world, &world.member, "plain", &room).await.0, 403);
    assert_eq!(
        join(&world, &world.member, "talk", "!nowhere:x").await.0,
        404
    );
    let (status, joined) = join(&world, &world.member, "talk", &room).await;
    assert_eq!(status, 200, "{joined}");
    assert_eq!(joined["url"], "wss://meet.example.test");
    assert_eq!(rung(&world, &world.admin).await, ["/apps/talk/room"]);
    let cloud = world.app.resolve::<Cloud>().await;
    let events = cloud
        .identity
        .audit
        .search(&AuditFilter::default(), 50)
        .await;
    let audited = events.expect("audit");
    assert!(
        audited
            .iter()
            .any(|event| event.action == "chat.call.token")
    );

    port.chat_join(&invocation(&world.admin), &room)
        .await
        .expect("accepted");
    assert_eq!(join(&world, &world.admin, "talk", &room).await.0, 200);
    assert!(rung(&world, &world.member).await.is_empty());

    for account in [&world.member, &world.admin] {
        world
            .app
            .delete(format!("/plugin-calls/talk/{room}"))
            .acting_as(account)
            .header("x-acloud-zone", "admin")
            .await
            .assert_status(204);
    }
    let rooms = [room.clone()];
    let running = port.calls_active(&invocation(&world.member), &rooms).await;
    assert!(running.expect("active").is_empty());
}
