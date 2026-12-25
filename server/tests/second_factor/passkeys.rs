use acloud_core::identity::Step;
use app::identity::challenge::{PendingLogin, PendingSso};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;
use webauthn_authenticator_rs::WebauthnAuthenticator;
use webauthn_authenticator_rs::softpasskey::SoftPasskey;
use webauthn_rs::prelude::{CreationChallengeResponse, RequestChallengeResponse};

use crate::second_factor::helpers::{cloud, password_login};
use crate::sso::{add_provider, provider};
use crate::support;

fn reaching_private_networks() -> Application {
    support::app_with_envs([("OIDC_ALLOW_PRIVATE_NETWORKS", "true")])
}

fn origin() -> url::Url {
    url::Url::parse("http://localhost").expect("origin")
}

pub async fn register(
    app: &Application,
    session: &TestResponse,
    authenticator: &mut SoftPasskey,
    name: &str,
) -> TestResponse {
    let options = app
        .post("/account/security/passkeys/options")
        .with_cookies_from(session)
        .json(json!({}))
        .await;
    options.assert_ok();
    let challenge: CreationChallengeResponse =
        serde_json::from_value(options.json()).expect("options");
    let credential = authenticator
        .do_registration(origin(), challenge)
        .expect("registration");

    app.post("/account/security/passkeys")
        .with_cookies_from(&options)
        .from("/account/security")
        .json(json!({ "name": name, "credential": credential }))
        .await
}

#[laravel::test(app = support::app)]
async fn a_passkey_registers_lists_and_can_be_removed(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let mut authenticator = SoftPasskey::new(true);
    let session = password_login(&app, "alice").await;
    session.assert_redirect_to("/files");

    let session = register(&app, &session, &mut authenticator, "Laptop").await;
    session.assert_redirect_back();

    let cloud = cloud(&app).await;
    let rows = cloud
        .identity
        .passkeys
        .list(account.user.id)
        .await
        .expect("rows");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Laptop");
    assert!(
        cloud
            .identity
            .factors
            .has_factor(account.user.id)
            .await
            .expect("factor")
    );
    app.delete(format!("/account/security/passkeys/{}", rows[0].id))
        .with_cookies_from(&session)
        .from("/account/security")
        .await
        .assert_redirect_back();
    assert!(
        !cloud
            .identity
            .factors
            .has_factor(account.user.id)
            .await
            .expect("factor")
    );
}

#[laravel::test(app = support::app)]
async fn a_passkey_completes_the_second_step_after_the_password(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let mut authenticator = SoftPasskey::new(true);
    let session = password_login(&app, "alice").await;
    register(&app, &session, &mut authenticator, "Laptop")
        .await
        .assert_redirect_back();
    let first = password_login(&app, "alice").await;
    first.assert_redirect_to("/login/challenge").assert_guest();

    let options = app
        .post("/login/challenge/passkey/options")
        .with_cookies_from(&first)
        .json(json!({}))
        .await;
    options.assert_ok();
    let challenge: RequestChallengeResponse =
        serde_json::from_value(options.json()).expect("options");
    let assertion = authenticator
        .do_authentication(origin(), challenge)
        .expect("assertion");
    let done = app
        .post("/login/challenge/passkey")
        .with_cookies_from(&options)
        .json(&assertion)
        .await;

    done.assert_redirect_to("/files")
        .assert_authenticated_as(&account);
    let again = app
        .post("/login/challenge/passkey")
        .with_cookies_from(&options)
        .from("/login/challenge")
        .json(&assertion)
        .await;
    again.assert_guest();
}

#[laravel::test(app = support::app)]
async fn a_passkey_signs_in_without_a_password_and_unknown_accounts_look_the_same(
    app: Application,
) {
    let account = support::member(&app, "alice", false).await;
    let mut authenticator = SoftPasskey::new(true);
    let session = password_login(&app, "alice").await;
    register(&app, &session, &mut authenticator, "Laptop")
        .await
        .assert_redirect_back();
    support::member(&app, "bob", false).await;

    let options = app
        .post("/login/passkey/options")
        .json(json!({ "login": "alice" }))
        .await;
    options.assert_ok();
    let challenge: RequestChallengeResponse =
        serde_json::from_value(options.json()).expect("options");
    let assertion = authenticator
        .do_authentication(origin(), challenge)
        .expect("assertion");
    let done = app
        .post("/login/passkey")
        .with_cookies_from(&options)
        .json(&assertion)
        .await;
    done.assert_redirect_to("/files")
        .assert_authenticated_as(&account);

    let nobody = app
        .post("/login/passkey/options")
        .json(json!({ "login": "nobody" }))
        .await;
    let without_keys = app
        .post("/login/passkey/options")
        .json(json!({ "login": "bob" }))
        .await;
    nobody.assert_ok();
    without_keys.assert_ok();
}

#[laravel::test(app = support::app)]
async fn an_assertion_for_another_account_does_not_sign_in(app: Application) {
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let mut alices = SoftPasskey::new(true);
    let mut bobs = SoftPasskey::new(true);
    let alice_session = password_login(&app, "alice").await;
    let bob_session = password_login(&app, "bob").await;
    register(&app, &alice_session, &mut alices, "Alice laptop")
        .await
        .assert_redirect_back();
    register(&app, &bob_session, &mut bobs, "Bob laptop")
        .await
        .assert_redirect_back();

    let options = app
        .post("/login/passkey/options")
        .json(json!({ "login": "alice" }))
        .await;
    let challenge: RequestChallengeResponse =
        serde_json::from_value(options.json()).expect("options");
    let stolen = bobs.do_authentication(origin(), challenge);

    if let Ok(assertion) = stolen {
        app.post("/login/passkey")
            .with_cookies_from(&options)
            .from("/login")
            .json(&assertion)
            .await
            .assert_guest();
    }
}

#[laravel::test(app = support::app)]
async fn a_passkey_taken_away_does_not_finish_a_sign_in_that_had_begun(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let mut authenticator = SoftPasskey::new(true);
    let session = password_login(&app, "alice").await;
    register(&app, &session, &mut authenticator, "Laptop")
        .await
        .assert_redirect_back();
    let options = app
        .post("/login/passkey/options")
        .json(json!({ "login": "alice" }))
        .await;
    let challenge: RequestChallengeResponse =
        serde_json::from_value(options.json()).expect("options");
    let assertion = authenticator
        .do_authentication(origin(), challenge)
        .expect("assertion");

    let cloud = cloud(&app).await;
    cloud
        .identity
        .factors
        .reset_all(account.user.id)
        .await
        .expect("reset");

    app.post("/login/passkey")
        .with_cookies_from(&options)
        .from("/login")
        .json(&assertion)
        .await
        .assert_guest();
}

#[laravel::test(app = support::app)]
async fn an_answer_given_to_confirm_a_change_does_not_sign_in(app: Application) {
    support::member(&app, "alice", false).await;
    let mut authenticator = SoftPasskey::new(true);
    let session = password_login(&app, "alice").await;
    let registered = register(&app, &session, &mut authenticator, "Laptop").await;
    let options = app
        .post("/account/security/confirm/passkey/options")
        .with_cookies_from(&registered)
        .json(json!({}))
        .await;
    options.assert_ok();
    let challenge = serde_json::from_value(options.json()).expect("options");
    let assertion = authenticator
        .do_authentication(origin(), challenge)
        .expect("assertion");

    app.post("/login/passkey")
        .with_cookies_from(&options)
        .header("accept", "application/json")
        .json(&assertion)
        .await
        .assert_status(422);
}

#[laravel::test(app = reaching_private_networks)]
async fn a_provider_sign_in_finished_with_a_passkey_ends_with_the_provider(app: Application) {
    let (issuer, _) = provider().await;
    add_provider(&app, json!({"issuer": issuer})).await;
    let account = support::member(&app, "alice", false).await;
    let mut authenticator = SoftPasskey::new(true);
    let session = password_login(&app, "alice").await;
    register(&app, &session, &mut authenticator, "Laptop")
        .await
        .assert_redirect_back();
    let cloud = cloud(&app).await;
    let mut pending = PendingLogin::new(account.user.id, false, "sso:keycloak");
    let provider = cloud.identity.providers.find_by_slug("keycloak").await;
    pending.sso = Some(PendingSso {
        provider_id: provider.expect("provider").id,
        issuer: issuer.clone(),
        subject: "alice-there".to_owned(),
        provider_sid: None,
        id_token_sealed: None,
    });
    let steps = &cloud.identity.steps;
    let token = steps.begin(Step::SecondFactor, Some(account.user.id), &pending);
    let token = token.await.expect("a begun sign-in");
    let options = app
        .post("/login/challenge/passkey/options")
        .with_session(json!({"steps": {"second_factor": token}}))
        .json(json!({}))
        .await;
    options.assert_ok();
    let challenge = serde_json::from_value(options.json()).expect("options");
    let assertion = authenticator
        .do_authentication(origin(), challenge)
        .expect("assertion");
    app.post("/login/challenge/passkey")
        .with_cookies_from(&options)
        .json(&assertion)
        .await
        .assert_authenticated_as(&account);

    let sessions = &cloud.identity.sessions;
    let ended = sessions.end_for_subject(&issuer, Some("alice-there"), None);
    assert_eq!(ended.await.expect("ended"), 1);
}

#[laravel::test(app = support::app)]
async fn a_stored_sign_in_that_is_in_no_list_is_signed_out(app: Application) {
    support::member(&app, "alice", false).await;
    let session = password_login(&app, "alice").await;
    app.get("/no/such/page")
        .with_cookies_from(&session)
        .await
        .assert_authenticated();

    app.get("/no/such/page")
        .with_cookies_from(&session)
        .with_session(json!({"device": null}))
        .await
        .assert_guest();
}
