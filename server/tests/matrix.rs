#![expect(clippy::expect_used)]

use crate::support;
use std::net::SocketAddr;

use acloud_core::Cloud;
use axum::Router;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn router(app: &Application) -> Router {
    app.boot().await.expect("boot");
    let cloud = app.resolve::<Cloud>().await;

    app::http::server::router(app, &cloud)
}

async fn call(
    router: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let payload = body.map_or_else(axum::body::Body::empty, |value| {
        axum::body::Body::from(value.to_string())
    });
    let mut request = builder.body(payload).expect("request");
    let peer: SocketAddr = "198.51.100.9:50000".parse().expect("peer");
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = router.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();

    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn sign_in(router: &Router, user: &str) -> String {
    let (status, body) = call(
        router,
        "POST",
        "/_matrix/client/v3/login",
        None,
        Some(json!({
            "type": "m.login.password",
            "identifier": { "type": "m.id.user", "user": user },
            "password": support::PASSWORD,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["access_token"].as_str().expect("token").to_owned()
}

#[laravel::test(app = support::app)]
async fn the_server_serves_matrix_discovery_next_to_the_web_app(app: Application) {
    let router = router(&app).await;

    let (status, versions) = call(&router, "GET", "/_matrix/client/versions", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        versions["unstable_features"]["org.matrix.simplified_msc3575"],
        true
    );
    let (_, well_known) = call(&router, "GET", "/.well-known/matrix/client", None, None).await;
    assert_eq!(well_known["m.homeserver"]["base_url"], "http://localhost");
    let (status, page) = call(&router, "GET", "/up", None, None).await;
    assert_eq!(status, StatusCode::OK, "{page}");
}

async fn open_dm(router: &Router, alice: &str, bob: &str) -> String {
    let invite = json!({ "is_direct": true, "invite": ["@bob:localhost"] });
    let (status, room) = call(
        router,
        "POST",
        "/_matrix/client/v3/createRoom",
        Some(alice),
        Some(invite),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{room}");
    let room = room["room_id"].as_str().expect("room").to_owned();
    let join = format!("/_matrix/client/v3/rooms/{room}/join");
    call(router, "POST", &join, Some(bob), Some(json!({}))).await;

    room
}

async fn exchange(router: &Router, room: &str, alice: &str, bob: &str) {
    let send = format!("/_matrix/client/v3/rooms/{room}/send/m.room.message/1");
    let text = json!({ "msgtype": "m.text", "body": "hello" });
    let (status, sent) = call(router, "PUT", &send, Some(alice), Some(text)).await;
    assert_eq!(status, StatusCode::OK, "{sent}");
    let (_, synced) = call(router, "GET", "/_matrix/client/v3/sync", Some(bob), None).await;
    assert!(
        synced["rooms"]["join"][room]["timeline"]["events"]
            .to_string()
            .contains("hello")
    );
    let event = sent["event_id"].as_str().expect("event");
    let receipt = format!("/_matrix/client/v3/rooms/{room}/receipt/m.read/{event}");
    let (status, _) = call(router, "POST", &receipt, Some(bob), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK);
}

#[laravel::test(app = support::app)]
async fn two_members_chat_through_the_mounted_server(app: Application) {
    support::member(&app, "root", true).await;
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let router = router(&app).await;
    let alice = sign_in(&router, "alice").await;
    let bob = sign_in(&router, "bob").await;
    let (_, name) = call(
        &router,
        "GET",
        "/_matrix/client/v3/account/whoami",
        Some(&alice),
        None,
    )
    .await;
    assert_eq!(name["user_id"], "@alice:localhost");
    let room = open_dm(&router, &alice, &bob).await;
    exchange(&router, &room, &alice, &bob).await;
}
