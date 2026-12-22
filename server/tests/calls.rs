#![expect(clippy::expect_used)]

use crate::support;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

const SECRET: &str = "a-long-enough-secret-for-hs256-signing-0123456789";
const KEY: &str = "acloud-key";
const URL: &str = "wss://meet.example.test";

fn calls_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("LIVEKIT_URL", URL),
            ("LIVEKIT_API_KEY", KEY),
            ("LIVEKIT_API_SECRET", SECRET),
        ])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

fn decoded(token: &str, secret: &str) -> Result<Value, jsonwebtoken::errors::Error> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_required_spec_claims(&["exp", "nbf", "iss", "sub"]);
    validation.validate_nbf = true;
    decode::<Value>(
        token,
        &DecodingKey::from_secret(secret.as_bytes())?,
        &validation,
    )
    .map(|data| data.claims)
}

async fn new_room(app: &Application, owner: &app::support::Account, lobby: bool) -> String {
    let created = app
        .post("/meet/rooms")
        .acting_as(owner)
        .json(json!({"title": "Weekly", "lobby": lobby}))
        .await;
    created.assert_created();
    created.json()["code"].as_str().expect("code").to_owned()
}

#[laravel::test(app = support::app)]
async fn with_calls_off_every_meeting_route_is_not_found(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    app.get("/meet").acting_as(&alice).await.assert_not_found();
    app.get("/meet/abc-defg-hij").await.assert_not_found();
    app.post("/meet/abc-defg-hij/token")
        .await
        .assert_not_found();
    app.post("/meet/rooms")
        .acting_as(&alice)
        .json(json!({"title": "x"}))
        .await
        .assert_not_found();
    app.get("/home")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("calls", false);
}

#[laravel::test(app = calls_app)]
async fn members_get_a_signed_short_lived_token_for_the_room(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let code = new_room(&app, &alice, true).await;

    assert!(acloud_core::calls::is_code(&code), "{code}");
    app.get("/home")
        .acting_as(&bob)
        .await
        .assert_inertia()
        .equals("calls", true);

    let response = app
        .post(format!("/meet/{code}/token"))
        .acting_as(&bob)
        .await;
    response.assert_ok();
    let body = response.json();
    assert_eq!(body["url"], URL);
    assert_eq!(body["identity"], bob.user.id.to_string());
    let token = body["token"].as_str().expect("token");

    let claims = decoded(token, SECRET).expect("signed with the shared secret");
    assert_eq!(claims["iss"], KEY);
    assert_eq!(claims["sub"], bob.user.id.to_string());
    assert_eq!(claims["name"], "bob");
    assert_eq!(body["expiresAt"], claims["exp"]);
    assert_grant(&claims, &code);
    assert!(decoded(token, "another-secret-another-secret-another!").is_err());
}

fn assert_grant(claims: &Value, code: &str) {
    let lifetime = claims["exp"].as_i64().expect("exp") - claims["nbf"].as_i64().expect("nbf");
    assert_eq!(lifetime, 600);
    let grant = &claims["video"];
    assert_eq!(grant["roomJoin"], true);
    assert_eq!(grant["room"], code);
    for right in ["canPublish", "canSubscribe", "canUpdateOwnMetadata"] {
        assert_eq!(grant[right], true, "{right}");
    }
}

async fn pending_id(app: &Application, owner: &app::support::Account, code: &str) -> i64 {
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let room = cloud.calls.room(code).await.expect("room");
    let waiting = cloud
        .calls
        .pending(owner.user.id, room.id)
        .await
        .expect("pending");
    waiting.first().expect("one request").id
}

#[laravel::test(app = calls_app)]
async fn unknown_rooms_and_strangers_get_no_token(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let code = new_room(&app, &alice, true).await;

    app.post("/meet/abc-defg-hij/token")
        .acting_as(&alice)
        .await
        .assert_not_found();
    app.post("/meet/not-a-code/token")
        .acting_as(&alice)
        .await
        .assert_not_found();
    app.post(format!("/meet/{code}/token"))
        .await
        .assert_forbidden();
    app.post("/meet/rooms")
        .json(json!({"title": "x"}))
        .await
        .assert_status(401);
}

async fn knock(app: &Application, code: &str) -> TestResponse {
    let page = format!("/meet/{code}");
    let first = app.get(&page).await;
    first
        .assert_ok()
        .assert_inertia()
        .component("meet/Room")
        .equals("access.state", "needsName")
        .equals("room.host", false);
    app.post(format!("/meet/{code}/guest"))
        .with_cookies_from(&first)
        .json(json!({"name": "  "}))
        .await
        .assert_status(422)
        .assert_json_path("field", "name");
    let knocked = app
        .post(format!("/meet/{code}/guest"))
        .with_cookies_from(&first)
        .json(json!({"name": "Gina Guest"}))
        .await;
    knocked.assert_redirect_to(&page);
    app.get(&page)
        .with_cookies_from(&knocked)
        .await
        .assert_inertia()
        .equals("access.state", "waiting")
        .equals("access.name", "Gina Guest");
    app.post(format!("/meet/{code}/token"))
        .with_cookies_from(&knocked)
        .await
        .assert_forbidden();
    knocked
}

#[laravel::test(app = calls_app)]
async fn only_the_host_sees_and_decides_requests(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let code = new_room(&app, &alice, true).await;
    let page = format!("/meet/{code}");
    knock(&app, &code).await;

    app.get(&page)
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("room.host", true)
        .equals("access.requests.0.name", "Gina Guest");
    app.get(&page)
        .acting_as(&bob)
        .await
        .assert_inertia()
        .missing("access.requests.0");
    let id = pending_id(&app, &alice, &code).await;
    app.put(format!("/meet/{code}/requests/{id}"))
        .acting_as(&bob)
        .json(json!({"admit": true}))
        .await
        .assert_forbidden();
}

#[laravel::test(app = calls_app)]
async fn a_guest_waits_in_the_lobby_until_the_host_admits_them(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let code = new_room(&app, &alice, true).await;
    let page = format!("/meet/{code}");
    let knocked = knock(&app, &code).await;
    let id = pending_id(&app, &alice, &code).await;

    app.put(format!("/meet/{code}/requests/{id}"))
        .acting_as(&alice)
        .from(&page)
        .json(json!({"admit": true}))
        .await
        .assert_redirect_back();
    app.get(&page)
        .with_cookies_from(&knocked)
        .await
        .assert_inertia()
        .equals("access.state", "ready");
    let token = app
        .post(format!("/meet/{code}/token"))
        .with_cookies_from(&knocked)
        .await;
    token.assert_ok();
    let claims = decoded(token.json()["token"].as_str().expect("token"), SECRET).expect("claims");
    assert_eq!(claims["name"], "Gina Guest");
    assert_eq!(claims["sub"], format!("guest-{id}"));
    assert_grant(&claims, &code);
}

#[laravel::test(app = calls_app)]
async fn a_denied_guest_never_gets_a_token(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let code = new_room(&app, &alice, true).await;
    let page = format!("/meet/{code}");
    let knocked = app
        .post(format!("/meet/{code}/guest"))
        .json(json!({"name": "Gus"}))
        .await;
    let id = pending_id(&app, &alice, &code).await;

    app.put(format!("/meet/{code}/requests/{id}"))
        .acting_as(&alice)
        .from(&page)
        .json(json!({"admit": false}))
        .await
        .assert_redirect_back();

    app.get(&page)
        .with_cookies_from(&knocked)
        .await
        .assert_inertia()
        .equals("access.state", "denied");
    app.post(format!("/meet/{code}/token"))
        .with_cookies_from(&knocked)
        .await
        .assert_forbidden();
}

#[laravel::test(app = calls_app)]
async fn a_room_without_lobby_lets_guests_in_at_once(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let code = new_room(&app, &alice, false).await;
    let knocked = app
        .post(format!("/meet/{code}/guest"))
        .json(json!({"name": "Gina"}))
        .await;

    app.post(format!("/meet/{code}/token"))
        .with_cookies_from(&knocked)
        .await
        .assert_ok();
}

#[laravel::test(app = calls_app)]
async fn guest_requests_are_rate_limited(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let code = new_room(&app, &alice, true).await;

    for _ in 0..10 {
        app.post(format!("/meet/{code}/guest"))
            .json(json!({"name": "Spam"}))
            .await
            .assert_redirect();
    }
    app.post(format!("/meet/{code}/guest"))
        .json(json!({"name": "Spam"}))
        .await
        .assert_status(429);
}

#[laravel::test(app = calls_app)]
async fn the_landing_page_lists_own_meetings_and_joins_by_code_or_link(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let code = new_room(&app, &alice, true).await;

    app.get("/meet")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .component("meet/Landing")
        .equals("meet.rooms.0.code", code.as_str())
        .equals("meet.rooms.0.host", true);
    app.post("/meet/join")
        .acting_as(&alice)
        .json(json!({"code": format!("https://cloud.example.test/meet/{}", code.to_uppercase())}))
        .await
        .assert_redirect_to(format!("/meet/{code}"));
    app.post("/meet/join")
        .acting_as(&alice)
        .json(json!({"code": "abc-defg-hij"}))
        .await
        .assert_status(422)
        .assert_json_path("code", "code_unknown");
    app.post("/meet")
        .acting_as(&alice)
        .json(json!({"title": "Retro"}))
        .await
        .assert_redirect();
}

fn may_use_media(response: &TestResponse) -> bool {
    let csp = response
        .header("content-security-policy")
        .unwrap_or_default();
    let devices = response.header("permissions-policy").unwrap_or_default();
    let reaches = csp
        .contains("connect-src 'self' wss://meet.example.test https://meet.example.test")
        && csp.contains("media-src 'self' blob: mediastream:");
    let opens = devices.contains("camera=(self), microphone=(self), display-capture=(self)");
    assert_eq!(reaches, opens, "{csp} / {devices}");
    if !opens {
        assert!(!csp.contains("meet.example.test"), "{csp}");
        assert!(devices.contains("camera=(), microphone=()"), "{devices}");
    }

    opens
}

#[laravel::test(app = calls_app)]
async fn only_the_call_page_may_use_the_camera_and_reach_livekit(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let code = new_room(&app, &alice, true).await;

    let call = app.get(format!("/meet/{code}")).acting_as(&alice).await;
    assert!(may_use_media(&call));
    let guest = app.get(format!("/meet/{code}")).await;
    assert!(may_use_media(&guest));

    for path in ["/meet", "/files", "/account", "/login"] {
        let page = app.get(path).acting_as(&alice).await;
        assert!(!may_use_media(&page), "{path}");
    }
    let stream = app.get(format!("/meet/{code}/token")).await;
    assert!(!may_use_media(&stream));
}

fn asset_version(page: &TestResponse) -> String {
    page.text()
        .replace("&quot;", "\"")
        .split("\"version\":\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the page version")
        .to_owned()
}

#[laravel::test(app = calls_app)]
async fn entering_and_leaving_a_page_with_media_is_a_full_page_load(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let code = new_room(&app, &alice, true).await;
    let room = format!("/meet/{code}");
    let version = asset_version(&app.get("/files").acting_as(&alice).await);
    let visit = |path: &str| {
        app.get(path)
            .acting_as(&alice)
            .header("x-inertia", "true")
            .header("x-inertia-version", &version)
    };

    visit(&room)
        .await
        .assert_status(409)
        .assert_header("x-inertia-location", &room);
    visit("/meet?from=call")
        .header("x-page-media", "on")
        .await
        .assert_status(409)
        .assert_header("x-inertia-location", "/meet?from=call");
    visit(&room).header("x-page-media", "on").await.assert_ok();
    visit("/meet").await.assert_ok();
}
