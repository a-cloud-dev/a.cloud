use app::identity::{totp, vault};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::sso::keycloak::{self, add_provider, cloud, fresh_login};

async fn alice_with_an_authenticator(app: &Application) -> String {
    let first = fresh_login(app, "alice").await;
    first.assert_redirect_to("/files").assert_authenticated();
    let cloud = cloud(app).await;
    let alice = cloud.users.find_by_username("alice").await.expect("alice");
    let secret = totp::new_secret();
    let factors = &cloud.identity.factors;
    factors
        .begin_totp(alice.id, &vault::seal(&secret).expect("seal"))
        .await
        .expect("begin");
    factors.confirm_totp(alice.id, 1).await.expect("confirm");

    secret
}

fn current_code(secret: &str) -> String {
    let clock = totp::totp(secret, "a.cloud", "alice").expect("totp");

    clock.generate(keycloak::now()).to_string()
}

async fn finish_with_code(app: &Application, held: &TestResponse, secret: &str) -> TestResponse {
    app.post("/login/challenge")
        .with_cookies_from(held)
        .from("/login/challenge")
        .json(json!({ "code": current_code(secret) }))
        .await
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn a_local_second_factor_is_asked_for_after_single_sign_on_by_default(app: Application) {
    add_provider(&app, json!({})).await;
    let secret = alice_with_an_authenticator(&app).await;

    let held = fresh_login(&app, "alice").await;

    held.assert_redirect_to("/login/challenge").assert_guest();
    let done = finish_with_code(&app, &held, &secret).await;
    done.assert_authenticated();
    let cloud = cloud(&app).await;
    let alice = cloud.users.find_by_username("alice").await.expect("alice");
    let sessions = cloud
        .identity
        .sessions
        .list(alice.id)
        .await
        .expect("sessions");
    assert!(
        sessions
            .iter()
            .any(|session| session.method == "sso:keycloak+totp")
    );
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn a_provider_that_takes_care_of_the_second_factor_signs_in_without_a_local_one(
    app: Application,
) {
    add_provider(&app, json!({ "providerHandlesSecondFactor": true })).await;
    alice_with_an_authenticator(&app).await;

    let done = fresh_login(&app, "alice").await;

    done.assert_redirect_to("/files").assert_authenticated();
}
