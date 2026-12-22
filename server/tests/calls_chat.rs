#![expect(clippy::expect_used)]

use crate::support;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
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

#[laravel::test(app = calls_app)]
async fn switching_chat_off_takes_the_data_right_from_everyone_but_the_host(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let code = new_room(&app, &alice, true).await;
    let publishes = |who: &app::support::Account| {
        let request = app.post(format!("/meet/{code}/token")).acting_as(who);
        async move {
            let response = request.await;
            let token = response.json()["token"].as_str().expect("token").to_owned();
            decoded(&token, SECRET).expect("claims")["video"]["canPublishData"].clone()
        }
    };

    assert_eq!(publishes(&bob).await, true);
    app.put(format!("/meet/{code}/chat"))
        .acting_as(&bob)
        .from("/meet")
        .json(json!({"chat": false}))
        .await
        .assert_forbidden();
    app.put(format!("/meet/{code}/chat"))
        .acting_as(&alice)
        .from("/meet")
        .json(json!({"chat": false}))
        .await
        .assert_redirect_back();

    assert_eq!(publishes(&bob).await, false);
    assert_eq!(publishes(&alice).await, true);
    app.get(format!("/meet/{code}"))
        .acting_as(&bob)
        .await
        .assert_inertia()
        .equals("room.chat", false);
}

#[laravel::test(app = calls_app)]
async fn the_lobby_stream_tells_a_decided_guest_and_then_ends(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let code = new_room(&app, &alice, false).await;
    let knocked = app
        .post(format!("/meet/{code}/guest"))
        .json(json!({"name": "Gina"}))
        .await;

    let stream = app
        .get(format!("/meet/{code}/events"))
        .with_cookies_from(&knocked)
        .await;

    stream.assert_ok();
    assert!(stream.text().contains("admitted"), "{}", stream.text());
    app.get("/meet/abc-defg-hij/events")
        .await
        .assert_not_found();
}

#[laravel::test(app = calls_app)]
async fn a_new_meeting_from_the_landing_page_opens_its_room(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    let created = app
        .post("/meet")
        .acting_as(&alice)
        .from("/meet")
        .json(json!({"title": "", "lobby": true}))
        .await;
    created.assert_redirect();
    let location = created.header("location").expect("location").to_owned();
    assert!(
        location.starts_with("/meet/") && location.len() > "/meet/".len(),
        "{location}"
    );
    app.get(&location).acting_as(&alice).await.assert_inertia();
}
