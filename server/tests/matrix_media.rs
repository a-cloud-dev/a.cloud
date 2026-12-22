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

async fn send(
    router: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Vec<u8>,
    kind: &str,
) -> (StatusCode, Vec<u8>) {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", kind);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let mut request = builder.body(axum::body::Body::from(body)).expect("request");
    let peer: SocketAddr = "198.51.100.9:50000".parse().expect("peer");
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = router.clone().oneshot(request).await.expect("response");
    let status = response.status();
    (
        status,
        response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes()
            .to_vec(),
    )
}

async fn json_call(
    router: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let (status, bytes) = send(
        router,
        method,
        path,
        token,
        body.to_string().into_bytes(),
        "application/json",
    )
    .await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

struct World {
    router: Router,
    alice: String,
    bob: String,
    carol: String,
}

async fn world(app: &Application) -> World {
    for (name, admin) in [
        ("root", true),
        ("alice", false),
        ("bob", false),
        ("carol", false),
    ] {
        support::member(app, name, admin).await;
    }
    let router = router(app).await;
    World {
        alice: sign_in(&router, "alice").await,
        bob: sign_in(&router, "bob").await,
        carol: sign_in(&router, "carol").await,
        router,
    }
}

async fn download(world: &World, token: &str, uri: &str) -> (StatusCode, Vec<u8>) {
    let path = format!(
        "/_matrix/client/v1/media/download/{}",
        uri.trim_start_matches("mxc://")
    );
    send(
        &world.router,
        "GET",
        &path,
        Some(token),
        Vec::new(),
        "text/plain",
    )
    .await
}

async fn upload(world: &World) -> String {
    let path = "/_matrix/media/v3/upload?filename=note.txt";
    let (status, answer) = send(
        &world.router,
        "POST",
        path,
        Some(&world.alice),
        b"hello media".to_vec(),
        "text/plain",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let found: Value = serde_json::from_slice(&answer).expect("json");
    found["content_uri"].as_str().expect("uri").to_owned()
}

async fn room_with_bob(world: &World) -> String {
    let body = json!({ "name": "Files", "invite": ["@bob:localhost"] });
    let (_, room) = json_call(
        &world.router,
        "POST",
        "/_matrix/client/v3/createRoom",
        Some(&world.alice),
        body,
    )
    .await;
    let room = room["room_id"].as_str().expect("room").to_owned();
    json_call(
        &world.router,
        "POST",
        &format!("/_matrix/client/v3/rooms/{room}/join"),
        Some(&world.bob),
        json!({}),
    )
    .await;
    room
}

async fn sign_in(router: &Router, user: &str) -> String {
    let (_, body) = json_call(
        router,
        "POST",
        "/_matrix/client/v3/login",
        None,
        json!({
            "type": "m.login.password",
            "identifier": { "type": "m.id.user", "user": user },
            "password": support::PASSWORD,
        }),
    )
    .await;
    body["access_token"].as_str().expect("token").to_owned()
}

#[laravel::test(app = support::app)]
async fn uploads_need_a_token_and_are_read_by_their_uploader(app: Application) {
    let world = world(&app).await;
    let (anonymous, _) = send(
        &world.router,
        "POST",
        "/_matrix/media/v3/upload",
        None,
        b"x".to_vec(),
        "text/plain",
    )
    .await;
    assert_eq!(anonymous, StatusCode::UNAUTHORIZED);
    let uri = upload(&world).await;
    let (status, bytes) = download(&world, &world.alice, &uri).await;
    assert_eq!(
        (status, bytes.as_slice()),
        (StatusCode::OK, b"hello media".as_slice())
    );
    assert_eq!(
        download(&world, &world.bob, &uri).await.0,
        StatusCode::NOT_FOUND
    );
    let (_, config) = json_call(
        &world.router,
        "GET",
        "/_matrix/client/v1/media/config",
        Some(&world.bob),
        json!({}),
    )
    .await;
    assert!(config["m.upload.size"].as_i64().expect("size") > 0);
}

#[laravel::test(app = support::app)]
async fn media_posted_in_a_room_is_read_by_its_members_and_nobody_else(app: Application) {
    let world = world(&app).await;
    let uri = upload(&world).await;
    let room = room_with_bob(&world).await;
    let content = json!({ "msgtype": "m.file", "body": "note.txt", "url": uri, "info": { "mimetype": "text/plain", "size": 11 } });
    let path = format!("/_matrix/client/v3/rooms/{room}/send/m.room.message/1");
    let (sent, _) = json_call(&world.router, "PUT", &path, Some(&world.alice), content).await;
    assert_eq!(sent, StatusCode::OK);
    let (member, bytes) = download(&world, &world.bob, &uri).await;
    assert_eq!(
        (member, bytes.as_slice()),
        (StatusCode::OK, b"hello media".as_slice())
    );
    assert_eq!(
        download(&world, &world.carol, &uri).await.0,
        StatusCode::NOT_FOUND
    );
}

fn http_pusher() -> Value {
    json!({
        "kind": "http", "app_id": "chat.example.app", "pushkey": "abc", "app_display_name": "App",
        "device_display_name": "Phone", "lang": "en",
        "data": { "url": "https://push.example.test/_matrix/push/v1/notify", "format": "event_id_only" },
    })
}

async fn pushers_of(world: &World, token: &str) -> Value {
    let (_, listed) = json_call(
        &world.router,
        "GET",
        "/_matrix/client/v3/pushers",
        Some(token),
        json!({}),
    )
    .await;
    listed["pushers"].clone()
}

#[laravel::test(app = support::app)]
async fn pushers_are_registered_listed_and_removed(app: Application) {
    let world = world(&app).await;
    let set = "/_matrix/client/v3/pushers/set";
    let (status, _) = json_call(&world.router, "POST", set, Some(&world.bob), http_pusher()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(pushers_of(&world, &world.bob).await[0]["pushkey"], "abc");
    assert_eq!(pushers_of(&world, &world.alice).await, json!([]));
    let mut gone = http_pusher();
    gone["kind"] = Value::Null;
    json_call(&world.router, "POST", set, Some(&world.bob), gone).await;
    assert_eq!(pushers_of(&world, &world.bob).await, json!([]));
}

#[laravel::test(app = support::app)]
async fn pushers_must_use_https_and_the_id_only_format(app: Application) {
    let world = world(&app).await;
    let set = "/_matrix/client/v3/pushers/set";
    let mut plain = http_pusher();
    plain["data"]["url"] = json!("http://push.example.test/notify");
    assert_eq!(
        json_call(&world.router, "POST", set, Some(&world.bob), plain)
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let mut full = http_pusher();
    full["data"]["format"] = json!("full");
    assert_eq!(
        json_call(&world.router, "POST", set, Some(&world.bob), full)
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(pushers_of(&world, &world.bob).await, json!([]));
}

#[laravel::test(app = support::app)]
async fn notifications_are_listed_for_the_recipient_only(app: Application) {
    let world = world(&app).await;
    let room = room_with_bob(&world).await;
    let path = format!("/_matrix/client/v3/rooms/{room}/send/m.room.message/9");
    json_call(
        &world.router,
        "PUT",
        &path,
        Some(&world.alice),
        json!({ "msgtype": "m.text", "body": "ping" }),
    )
    .await;
    let list = "/_matrix/client/v3/notifications";
    let (_, notes) = json_call(&world.router, "GET", list, Some(&world.bob), json!({})).await;
    assert_eq!(
        notes["notifications"][0]["event"]["content"]["body"],
        "ping"
    );
    assert_eq!(notes["notifications"][0]["read"], false);
    let (_, empty) = json_call(&world.router, "GET", list, Some(&world.alice), json!({})).await;
    assert_eq!(empty["notifications"], json!([]));
}

fn png() -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(640, 480, image::Rgb([94, 106, 210]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("png");
    bytes.into_inner()
}

#[laravel::test(app = support::app)]
async fn the_matrix_thumbnail_is_a_small_webp_for_the_room_only(app: Application) {
    let world = world(&app).await;
    let original = png();
    let path = "/_matrix/media/v3/upload?filename=big.png";
    let (_, answer) = send(
        &world.router,
        "POST",
        path,
        Some(&world.alice),
        original.clone(),
        "image/png",
    )
    .await;
    let found: Value = serde_json::from_slice(&answer).expect("json");
    let uri = found["content_uri"].as_str().expect("uri").to_owned();
    let thumb = format!(
        "/_matrix/client/v1/media/thumbnail/{}?width=96&height=96",
        uri.trim_start_matches("mxc://")
    );
    let (own, bytes) = send(
        &world.router,
        "GET",
        &thumb,
        Some(&world.alice),
        Vec::new(),
        "text/plain",
    )
    .await;
    assert_eq!(own, StatusCode::OK);
    assert!(bytes.len() < original.len());
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(
        send(
            &world.router,
            "GET",
            &thumb,
            Some(&world.bob),
            Vec::new(),
            "text/plain"
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
}
