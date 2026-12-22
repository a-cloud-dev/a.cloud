#![expect(clippy::expect_used)]

use crate::support;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const SECRET: &str = "a-long-enough-secret-for-hs256-signing-0123456789";

fn calls_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("LIVEKIT_URL", "wss://meet.example.test"),
            ("LIVEKIT_API_KEY", "acloud-key"),
            ("LIVEKIT_API_SECRET", SECRET),
        ])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

fn claims(token: &str) -> Value {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_required_spec_claims(&["exp", "nbf", "iss", "sub"]);
    decode::<Value>(
        token,
        &DecodingKey::from_secret(SECRET.as_bytes()).expect("key"),
        &validation,
    )
    .expect("claims")
    .claims
}

async fn open_room(
    app: &Application,
    owner: &app::support::Account,
    other: &app::support::Account,
) -> String {
    let created = app
        .post("/chat/rooms")
        .acting_as(owner)
        .json(json!({ "name": "Standup", "members": [other.user.username] }))
        .await;
    let room = created
        .header("location")
        .expect("location")
        .trim_start_matches("/chat/")
        .to_owned();
    app.post(format!("/chat/rooms/{room}/join"))
        .acting_as(other)
        .await
        .assert_redirect();
    room
}

#[laravel::test(app = calls_app)]
async fn a_call_starts_from_a_room_and_is_announced_to_its_members(app: Application) {
    support::member(&app, "root", true).await;
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let room = open_room(&app, &alice, &bob).await;
    let idle = app.get(format!("/chat/{room}")).acting_as(&bob).await;
    idle.assert_inertia()
        .equals("chat.calls", true)
        .equals("chat.room.call.available", true)
        .equals("chat.room.call.active", false);
    let joined = app
        .post(format!("/chat/rooms/{room}/call"))
        .acting_as(&alice)
        .await;
    joined.assert_ok();
    let body = joined.json();
    assert_eq!(body["url"], "wss://meet.example.test");
    let token = claims(body["token"].as_str().expect("token"));
    assert_eq!(token["video"]["room"], body["room"]);
    assert!(body["room"].as_str().expect("room").starts_with("matrix-"));
    assert!(
        token["sub"]
            .as_str()
            .expect("sub")
            .starts_with("@alice:localhost:WEB")
    );
    let running = app.get(format!("/chat/{room}")).acting_as(&bob).await;
    running
        .assert_inertia()
        .equals("chat.room.call.active", true);
    let device = body["identity"]
        .as_str()
        .expect("identity")
        .rsplit(':')
        .next()
        .expect("device")
        .to_owned();
    app.delete(format!("/chat/rooms/{room}/call"))
        .acting_as(&alice)
        .header("x-chat-device", device)
        .await
        .assert_no_content();
    let ended = app.get(format!("/chat/{room}")).acting_as(&bob).await;
    ended
        .assert_inertia()
        .equals("chat.room.call.active", false);
}

#[laravel::test(app = calls_app)]
async fn only_members_get_a_call_token(app: Application) {
    support::member(&app, "root", true).await;
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let carol = support::member(&app, "carol", false).await;
    let room = open_room(&app, &alice, &bob).await;
    app.post(format!("/chat/rooms/{room}/call"))
        .acting_as(&carol)
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn with_calls_off_rooms_offer_no_call_and_the_token_route_is_not_found(app: Application) {
    support::member(&app, "root", true).await;
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let room = open_room(&app, &alice, &bob).await;
    app.get(format!("/chat/{room}"))
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("chat.calls", false)
        .equals("chat.room.call.available", false);
    app.post(format!("/chat/rooms/{room}/call"))
        .acting_as(&alice)
        .await
        .assert_not_found();
}

#[laravel::test(app = calls_app)]
async fn chat_pages_may_use_the_camera_and_reach_livekit(app: Application) {
    support::member(&app, "root", true).await;
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let room = open_room(&app, &alice, &bob).await;

    for path in ["/chat".to_owned(), format!("/chat/{room}")] {
        let page = app.get(&path).acting_as(&alice).await;
        let csp = page.header("content-security-policy").unwrap_or_default();
        let devices = page.header("permissions-policy").unwrap_or_default();
        assert!(csp.contains("wss://meet.example.test"), "{path}: {csp}");
        assert!(devices.contains("camera=(self)"), "{path}: {devices}");
    }
}

#[laravel::test(app = support::app)]
async fn with_calls_off_chat_pages_keep_the_strict_headers(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    let page = app.get("/chat").acting_as(&alice).await;

    let csp = page.header("content-security-policy").unwrap_or_default();
    assert!(csp.contains("connect-src 'self';"), "{csp}");
    assert!(!csp.contains("media-src"), "{csp}");
    assert_eq!(
        page.header("permissions-policy"),
        Some("camera=(), microphone=(), geolocation=()")
    );
}
