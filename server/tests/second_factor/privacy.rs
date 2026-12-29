use std::collections::BTreeSet;

use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use webauthn_authenticator_rs::softpasskey::SoftPasskey;

use crate::second_factor::helpers::{enrol, password_login};
use crate::second_factor::passkeys::register;
use crate::support;

fn shape(value: &Value, prefix: &str, into: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                let path = format!("{prefix}.{key}");
                into.insert(path.clone());
                shape(inner, &path, into);
            }
        }
        Value::Array(items) => {
            for inner in items {
                shape(inner, &format!("{prefix}[]"), into);
            }
        }
        _ => {}
    }
}

fn shape_of(response: &TestResponse) -> BTreeSet<String> {
    let mut paths = BTreeSet::new();
    shape(&response.json(), "", &mut paths);
    paths
}

async fn options_for(app: &Application, login: &str) -> TestResponse {
    let response = app
        .post("/login/passkey/options")
        .json(json!({ "login": login }))
        .await;
    response.assert_ok();

    response
}

#[laravel::test(app = support::app)]
async fn the_second_step_shows_nothing_to_someone_without_the_password(app: Application) {
    let account = support::member(&app, "alice", false).await;
    enrol(&app, &account).await;

    app.get("/login/challenge")
        .await
        .assert_redirect_to("/login");
    app.post("/login/challenge")
        .form([("code", "123456")])
        .await
        .assert_redirect_to("/login")
        .assert_guest();
    app.post("/login/challenge/passkey/options")
        .json(json!({}))
        .await
        .assert_status(422);
    app.post("/login/challenge/passkey")
        .json(json!({}))
        .await
        .assert_redirect_to("/login");
}

#[laravel::test(app = support::app)]
async fn a_wrong_password_answers_the_same_for_accounts_with_and_without_a_second_factor(
    app: Application,
) {
    let protected = support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    enrol(&app, &protected).await;

    for login in ["alice", "bob", "nobody"] {
        app.post("/login")
            .from("/login")
            .form([("login", login), ("password", "not the password")])
            .await
            .assert_invalid_messages(&[("login", "credentials_invalid")])
            .assert_guest();
    }
}

#[laravel::test(app = support::app)]
async fn passkey_sign_in_answers_alike_for_unknown_plain_and_passkey_accounts(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let session = password_login(&app, "alice").await;
    let mut authenticator = SoftPasskey::new(true);
    register(&app, &session, &mut authenticator, "Laptop")
        .await
        .assert_redirect_back();
    let _ = alice;

    let with_key = options_for(&app, "alice").await;
    let without_key = options_for(&app, "bob").await;
    let unknown = options_for(&app, "nobody").await;

    let real = shape_of(&with_key);
    let fake = shape_of(&unknown);
    let differences: Vec<_> = real.symmetric_difference(&fake).collect();
    assert!(differences.is_empty(), "{differences:?}");
    assert_eq!(shape_of(&without_key), real);
    let decoy_id =
        |response: &TestResponse| response.json()["publicKey"]["allowCredentials"][0]["id"].clone();
    assert_eq!(
        decoy_id(&unknown),
        decoy_id(&options_for(&app, "nobody").await)
    );
    assert_ne!(decoy_id(&unknown), decoy_id(&without_key));
    assert_ne!(
        unknown.json()["publicKey"]["challenge"],
        options_for(&app, "nobody").await.json()["publicKey"]["challenge"]
    );
}

#[laravel::test(app = support::app)]
async fn a_decoy_challenge_never_signs_anyone_in_and_fails_like_a_wrong_assertion(
    app: Application,
) {
    support::member(&app, "bob", false).await;
    let options = options_for(&app, "bob").await;

    let failed = app
        .post("/login/passkey")
        .with_cookies_from(&options)
        .from("/login")
        .json(json!({ "id": "x", "rawId": "eA", "type": "public-key", "extensions": {},
            "response": { "authenticatorData": "eA", "clientDataJSON": "eA", "signature": "eA", "userHandle": null } }))
        .await;

    failed
        .assert_status(422)
        .assert_json_path("message", "passkey_invalid");
    app.get("/files")
        .with_cookies_from(&failed)
        .await
        .assert_redirect_to("/login");
}

#[laravel::test(app = support::app)]
async fn with_single_sign_on_only_members_look_the_same_as_unknown_names(app: Application) {
    let admin = support::member(&app, "root", true).await;
    support::member(&app, "alice", false).await;
    app.put("/admin/sso/settings")
        .acting_as(&admin)
        .with_session(support::confirmed())
        .json(json!({ "ssoOnly": true, "twoFactorPolicy": "optional" }))
        .await
        .assert_redirect();

    let member = options_for(&app, "alice").await;
    let unknown = options_for(&app, "nobody").await;

    assert_eq!(shape_of(&member), shape_of(&unknown));
}
