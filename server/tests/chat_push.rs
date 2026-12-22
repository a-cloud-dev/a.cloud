#![expect(clippy::expect_used)]

use crate::support;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::matrix_client::{json_call, router, sign_in};
use axum::Router;
use axum::extract::State;
use axum::routing::post;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

#[derive(Clone)]
struct Gateway {
    seen: Arc<Mutex<Vec<Value>>>,
    status: u16,
    answer: Value,
}

async fn receive(
    State(gateway): State<Gateway>,
    axum::Json(body): axum::Json<Value>,
) -> (axum::http::StatusCode, axum::Json<Value>) {
    gateway.seen.lock().expect("lock").push(body);
    (
        axum::http::StatusCode::from_u16(gateway.status).expect("status"),
        axum::Json(gateway.answer.clone()),
    )
}

async fn serve(status: u16, answer: Value) -> (String, Arc<Mutex<Vec<Value>>>) {
    let gateway = Gateway {
        seen: Arc::default(),
        status,
        answer,
    };
    let seen = Arc::clone(&gateway.seen);
    let app = Router::new()
        .route("/notify", post(receive))
        .with_state(gateway);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = listener.local_addr().expect("addr").port();
    tokio::spawn(async move { axum::serve(listener, app).await.expect("serve") });
    (format!("127.0.0.1:{port}"), seen)
}

fn push_app(allow_local: bool) -> Application {
    app::testing::configure()
        .with_envs([(
            "CHAT_PUSH_ALLOW_LOCAL",
            if allow_local { "true" } else { "false" },
        )])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

fn local_app() -> Application {
    push_app(true)
}

fn closed_app() -> Application {
    push_app(false)
}

async fn wait_for(seen: &Arc<Mutex<Vec<Value>>>, count: usize) -> bool {
    for _ in 0..40 {
        if seen.lock().expect("lock").len() >= count {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    false
}

async fn setup(app: &Application, url: &str) -> (axum::Router, String, String, String) {
    for (name, admin) in [("root", true), ("alice", false), ("bob", false)] {
        support::member(app, name, admin).await;
    }
    let router = router(app).await;
    let (alice, bob) = (
        sign_in(&router, "alice").await,
        sign_in(&router, "bob").await,
    );
    let pusher = json!({
        "kind": "http", "app_id": "chat.example.app", "pushkey": "key-1", "app_display_name": "App",
        "device_display_name": "Phone", "lang": "en", "data": { "url": url, "format": "event_id_only" },
    });
    json_call(
        &router,
        "POST",
        "/_matrix/client/v3/pushers/set",
        Some(&bob),
        pusher,
    )
    .await;
    let body = json!({ "name": "Ops", "invite": ["@bob:localhost"] });
    let (_, room) = json_call(
        &router,
        "POST",
        "/_matrix/client/v3/createRoom",
        Some(&alice),
        body,
    )
    .await;
    let room = room["room_id"].as_str().expect("room").to_owned();
    json_call(
        &router,
        "POST",
        &format!("/_matrix/client/v3/rooms/{room}/join"),
        Some(&bob),
        json!({}),
    )
    .await;
    (router, alice, bob, room)
}

async fn say(router: &axum::Router, alice: &str, room: &str, txn: &str) {
    let path = format!("/_matrix/client/v3/rooms/{room}/send/m.room.message/{txn}");
    json_call(
        router,
        "PUT",
        &path,
        Some(alice),
        json!({ "msgtype": "m.text", "body": "top secret words" }),
    )
    .await;
}

#[laravel::test(app = local_app)]
async fn a_notification_is_posted_to_the_pusher_with_ids_and_counts_only(app: Application) {
    let (host, seen) = serve(200, json!({ "rejected": [] })).await;
    let (router, alice, _, room) = setup(&app, &format!("http://{host}/notify")).await;
    say(&router, &alice, &room, "1").await;
    assert!(wait_for(&seen, 1).await, "no push arrived");
    let body = seen.lock().expect("lock")[0].clone();
    let note = &body["notification"];
    assert_eq!(note["room_id"], room.as_str());
    assert!(note["event_id"].as_str().expect("event").starts_with('$'));
    assert_eq!(note["counts"]["unread"], 1);
    assert_eq!(note["devices"][0]["pushkey"], "key-1");
    assert_eq!(note["devices"][0]["app_id"], "chat.example.app");
    assert!(!body.to_string().contains("top secret"));
    assert!(note.get("content").is_none() && note.get("sender").is_none());
}

#[laravel::test(app = local_app)]
async fn a_pushkey_the_gateway_rejects_is_removed(app: Application) {
    let (host, seen) = serve(200, json!({ "rejected": ["key-1"] })).await;
    let (router, alice, bob, room) = setup(&app, &format!("http://{host}/notify")).await;
    say(&router, &alice, &room, "1").await;
    assert!(wait_for(&seen, 1).await, "no push arrived");
    tokio::time::sleep(Duration::from_millis(800)).await;
    let (_, listed) = json_call(
        &router,
        "GET",
        "/_matrix/client/v3/pushers",
        Some(&bob),
        json!({}),
    )
    .await;
    assert_eq!(listed["pushers"], json!([]));
}

#[laravel::test(app = local_app)]
async fn a_failing_gateway_is_retried_later_and_the_pusher_stays(app: Application) {
    let (host, seen) = serve(503, json!({})).await;
    let (router, alice, bob, room) = setup(&app, &format!("http://{host}/notify")).await;
    say(&router, &alice, &room, "1").await;
    assert!(wait_for(&seen, 1).await, "no push arrived");
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(seen.lock().expect("lock").len(), 1);
    let (_, listed) = json_call(
        &router,
        "GET",
        "/_matrix/client/v3/pushers",
        Some(&bob),
        json!({}),
    )
    .await;
    assert_eq!(listed["pushers"][0]["pushkey"], "key-1");
}

#[laravel::test(app = closed_app)]
async fn local_addresses_are_never_called_and_plain_http_is_refused(app: Application) {
    let (host, seen) = serve(200, json!({})).await;
    let (router, alice, bob, room) = setup(&app, &format!("https://{host}/notify")).await;
    say(&router, &alice, &room, "1").await;
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert!(seen.lock().expect("lock").is_empty());
    let plain = json!({
        "kind": "http", "app_id": "plain", "pushkey": "k2",
        "data": { "url": format!("http://{host}/notify"), "format": "event_id_only" },
    });
    let (status, _) = json_call(
        &router,
        "POST",
        "/_matrix/client/v3/pushers/set",
        Some(&bob),
        plain,
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
}

#[laravel::test(app = local_app)]
async fn people_without_a_pusher_cost_no_requests(app: Application) {
    let (host, seen) = serve(200, json!({})).await;
    let (router, alice, bob, room) = setup(&app, &format!("http://{host}/notify")).await;
    let gone = json!({ "kind": null, "app_id": "chat.example.app", "pushkey": "key-1" });
    json_call(
        &router,
        "POST",
        "/_matrix/client/v3/pushers/set",
        Some(&bob),
        gone,
    )
    .await;
    say(&router, &alice, &room, "1").await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(seen.lock().expect("lock").is_empty());
}
