#![expect(clippy::expect_used)]

use crate::support;
use std::net::SocketAddr;
use std::sync::Arc;

use acloud_core::Cloud;
use acloud_core::capabilities::{Capabilities, Invocation, Principal};
use acloud_core::identity::AuditFilter;
use acloud_matrix::Matrix;
use app::support::Account;
use axum::Router;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tower::ServiceExt;

const SECRET: &str = "0123456789abcdef0123456789abcdef0123";
const KEY: &str = "acloud-key";
const URL: &str = "wss://meet.example.test";

fn app_with(calls: bool) -> Application {
    let mut builder = app::testing::configure();
    if calls {
        builder = builder.with_envs([
            ("LIVEKIT_URL", URL),
            ("LIVEKIT_API_KEY", KEY),
            ("LIVEKIT_API_SECRET", SECRET),
        ]);
    }
    builder
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

fn calls_on() -> Application {
    app_with(true)
}

fn calls_off() -> Application {
    app_with(false)
}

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
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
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
    let login = json!({
        "type": "m.login.password",
        "identifier": { "type": "m.id.user", "user": user },
        "password": support::PASSWORD,
    });
    let (status, body) = call(
        router,
        "POST",
        "/_matrix/client/v3/login",
        None,
        Some(login),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    body["access_token"].as_str().expect("token").to_owned()
}

async fn openid(router: &Router, token: &str, mxid: &str) -> Value {
    let path = format!("/_matrix/client/v3/user/{mxid}/openid/request_token");
    let (status, body) = call(router, "POST", &path, Some(token), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    body
}

async fn two_members(app: &Application) -> (Router, String, String, String) {
    support::member(app, "root", true).await;
    support::member(app, "alice", false).await;
    support::member(app, "bob", false).await;
    let router = router(app).await;
    let alice = sign_in(&router, "alice").await;
    let bob = sign_in(&router, "bob").await;
    let invite = json!({ "invite": ["@bob:localhost"] });
    let (_, room) = call(
        &router,
        "POST",
        "/_matrix/client/v3/createRoom",
        Some(&alice),
        Some(invite),
    )
    .await;
    let room = room["room_id"].as_str().expect("room").to_owned();

    (router, alice, bob, room)
}

fn focus_body(room: &str, openid: &Value) -> Value {
    json!({ "room": room, "device_id": "DEVICE", "openid_token": openid })
}

#[laravel::test(app = calls_on)]
async fn the_well_known_names_our_own_focus_when_calls_are_on(app: Application) {
    let router = router(&app).await;
    let (_, well_known) = call(&router, "GET", "/.well-known/matrix/client", None, None).await;

    assert_eq!(
        well_known["org.matrix.msc4143.rtc_foci"][0]["type"],
        "livekit"
    );
    assert_eq!(
        well_known["org.matrix.msc4143.rtc_foci"][0]["livekit_service_url"],
        "http://localhost/livekit"
    );
}

#[laravel::test(app = calls_off)]
async fn without_calls_there_is_no_focus_and_no_token(app: Application) {
    let (router, alice, _, room) = two_members(&app).await;
    let (_, well_known) = call(&router, "GET", "/.well-known/matrix/client", None, None).await;
    assert!(well_known.get("org.matrix.msc4143.rtc_foci").is_none());
    let token = openid(&router, &alice, "@alice:localhost").await;
    let (status, _) = call(
        &router,
        "POST",
        "/livekit/sfu/get",
        None,
        Some(focus_body(&room, &token)),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND);
}

async fn focus(router: &Router, room: &str, openid: &Value) -> (StatusCode, Value) {
    call(
        router,
        "POST",
        "/livekit/sfu/get",
        None,
        Some(focus_body(room, openid)),
    )
    .await
}

fn claims_of(minted: &Value) -> app::support::call_tokens::Claims {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[KEY]);
    validation.validate_nbf = true;
    decode::<app::support::call_tokens::Claims>(
        minted["jwt"].as_str().expect("jwt"),
        &DecodingKey::from_secret(SECRET.as_bytes()).expect("key"),
        &validation,
    )
    .expect("a valid token")
    .claims
}

#[laravel::test(app = calls_on)]
async fn a_room_member_gets_a_token_for_the_rooms_livekit_room(app: Application) {
    let (router, alice, _, room) = two_members(&app).await;
    let alice_id = openid(&router, &alice, "@alice:localhost").await;
    let (status, minted) = focus(&router, &room, &alice_id).await;
    assert_eq!(status, StatusCode::OK, "{minted}");
    assert_eq!(minted["url"], URL);
    let claims = claims_of(&minted);
    assert_eq!(claims.sub, "@alice:localhost:DEVICE");
    assert_eq!(
        claims.video.room,
        app::support::call_tokens::matrix_room_name(&room)
    );
    assert!(claims.exp - claims.iat <= 600);
}

#[laravel::test(app = calls_on)]
async fn invitees_outsiders_and_bad_tokens_get_no_token_and_joining_changes_that(app: Application) {
    let (router, alice, bob, room) = two_members(&app).await;
    let invited = openid(&router, &bob, "@bob:localhost").await;
    assert_eq!(
        focus(&router, &room, &invited).await.0,
        StatusCode::FORBIDDEN
    );
    let join = format!("/_matrix/client/v3/rooms/{room}/join");
    call(&router, "POST", &join, Some(&bob), Some(json!({}))).await;
    let (status, bobs) = focus(&router, &room, &invited).await;
    assert_eq!(status, StatusCode::OK, "{bobs}");
    let alice_id = openid(&router, &alice, "@alice:localhost").await;
    let (_, alices) = focus(&router, &room, &alice_id).await;
    assert_eq!(claims_of(&bobs).video.room, claims_of(&alices).video.room);
    let bogus = json!({ "access_token": "bogus" });
    assert_eq!(focus(&router, &room, &bogus).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        focus(&router, "!other", &alice_id).await.0,
        StatusCode::FORBIDDEN
    );
}

#[laravel::test(app = calls_on)]
async fn openid_tokens_are_only_for_oneself_and_the_focus_answers_cross_origin_requests(
    app: Application,
) {
    let (router, alice, _, _) = two_members(&app).await;
    let path = "/_matrix/client/v3/user/@bob:localhost/openid/request_token";
    let (status, _) = call(&router, "POST", path, Some(&alice), Some(json!({}))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let mut request = Request::builder()
        .method("OPTIONS")
        .uri("/livekit/sfu/get")
        .header("origin", "https://call.example")
        .header("access-control-request-method", "POST")
        .header("access-control-request-headers", "content-type")
        .body(axum::body::Body::empty())
        .expect("request");
    let peer: SocketAddr = "198.51.100.9:50000".parse().expect("peer");
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = router.clone().oneshot(request).await.expect("response");

    assert!(
        response
            .headers()
            .contains_key("access-control-allow-origin")
    );
}

async fn port_of(app: &Application) -> Capabilities {
    let cloud = app.resolve::<Cloud>().await;
    let matrix = app.resolve::<Matrix>().await;
    Capabilities::new(cloud.db.clone())
        .with_chat(cloud.chat.clone(), Some(Arc::new((*matrix).clone())))
        .with_calls(true)
}

async fn caller_and_room(app: &Application) -> (Account, Account, String) {
    support::member(app, "root", true).await;
    let alice = support::member(app, "alice", false).await;
    let bob = support::member(app, "bob", false).await;
    let router = router(app).await;
    let token = sign_in(&router, "alice").await;
    let create = "/_matrix/client/v3/createRoom";
    let (_, made) = call(&router, "POST", create, Some(&token), Some(json!({}))).await;
    let room = made["room_id"].as_str().expect("room").to_owned();

    (alice, bob, room)
}

fn invocation_of(account: &Account) -> Invocation {
    Invocation {
        scope: "main".into(),
        generation: 1,
        tenant: "main".into(),
        plugin: "chat".into(),
        digest: "test".into(),
        principal: Principal::User(account.user.id),
    }
}

async fn expect_one_token(app: &Application, alice: &Account, bob: &Account, ticket: &str) {
    let body = json!({ "ticket": ticket });
    app.post("/calls")
        .acting_as(bob)
        .json(&body)
        .await
        .assert_status(404);
    let joined = app.post("/calls").acting_as(alice).json(&body).await;
    joined.assert_status(200);
    app.post("/calls")
        .acting_as(alice)
        .json(&body)
        .await
        .assert_status(404);
}

async fn audited_actions(app: &Application) -> Vec<String> {
    let cloud = app.resolve::<Cloud>().await;
    let events = cloud
        .identity
        .audit
        .search(&AuditFilter::default(), 50)
        .await;

    events
        .expect("audit")
        .into_iter()
        .map(|event| event.action)
        .collect()
}

#[laravel::test(app = calls_on)]
async fn a_call_ticket_gets_one_token_announces_the_call_and_leaving_ends_it(app: Application) {
    let (alice, bob, room) = caller_and_room(&app).await;
    let port = port_of(&app).await;
    let invocation = invocation_of(&alice);
    let ticket = port
        .calls_join(&invocation, &room)
        .await
        .expect("ticket")
        .id;

    expect_one_token(&app, &alice, &bob, &ticket).await;

    let rooms = [room.clone()];
    let running = port
        .calls_active(&invocation, &rooms)
        .await
        .expect("active");
    assert_eq!(running[0].participants[0].person, alice.user.id.to_string());
    assert!(running[0].participants[0].device.starts_with("CALL"));
    port.calls_leave(&invocation, &room).await.expect("leave");
    let ended = port
        .calls_active(&invocation, &rooms)
        .await
        .expect("active");
    assert!(ended.is_empty());
    assert!(
        audited_actions(&app)
            .await
            .contains(&"chat.call.token".to_owned())
    );
}
