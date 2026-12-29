use acloud_core::identity::{NewLoginSession, SsoSession};
use app::support::Account;
use laravel::Application;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use webauthn_authenticator_rs::softpasskey::SoftPasskey;

use super::helpers::{cloud, code_for, password_login};
use super::passkeys::register;
use crate::support;

const ISSUER: &str = "https://issuer.example";

async fn signed_in_over_the_provider(app: &Application, account: &Account) -> TestResponse {
    let cloud = cloud(app).await;
    let login = password_login(app, &account.user.username).await;
    let providers = &cloud.identity.providers;
    let form = acloud_core::identity::ProviderForm {
        slug: "there".to_owned(),
        label: "There".to_owned(),
        issuer: ISSUER.to_owned(),
        client_id: "a.cloud".to_owned(),
        scopes: "openid".to_owned(),
        is_enabled: true,
        auto_create: false,
        link_by_verified_email: false,
        allowed_domains: Vec::new(),
        allowed_groups: Vec::new(),
        claim_username: "preferred_username".to_owned(),
        claim_display_name: "name".to_owned(),
        claim_email: "email".to_owned(),
        claim_quota: None,
        claim_groups: None,
        claim_admin: None,
        admin_values: Vec::new(),
        sync_groups: false,
        provider_handles_second_factor: false,
    };
    let provider = providers.create(&form, None).await.expect("provider");
    let sign_in = NewLoginSession {
        user_id: account.user.id,
        method: "sso:there".to_owned(),
        ip: "192.0.2.1".to_owned(),
        user_agent: String::new(),
        sso: Some(SsoSession {
            provider_id: provider.id,
            issuer: ISSUER.to_owned(),
            subject: "alice-there".to_owned(),
            provider_sid: None,
            id_token_sealed: None,
        }),
    };
    let token = cloud.identity.sessions.create(sign_in).await.expect("row");
    let page = app
        .get("/account/security")
        .with_cookies_from(&login)
        .with_session(json!({ "device": token }))
        .await;
    page.assert_ok();
    page
}

async fn the_provider_still_ends(app: &Application, account: &Account, session: &TestResponse) {
    let sessions = cloud(app).await.identity.sessions.clone();
    let listed = sessions.list(account.user.id).await.expect("sessions");
    assert_eq!(listed.iter().filter(|one| one.is_sso).count(), 1);
    assert_eq!(listed.len(), 1);

    let ended = sessions.end_for_subject(ISSUER, Some("alice-there"), None);
    assert_eq!(ended.await.expect("ended"), 1);

    app.get("/files")
        .with_cookies_from(session)
        .await
        .assert_redirect_to("/login")
        .assert_guest();
}

#[laravel::test(app = support::app)]
async fn an_authenticator_app_added_later_keeps_the_tie_to_the_provider(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let session = signed_in_over_the_provider(&app, &account).await;

    let setup = app
        .post("/account/security/totp")
        .with_cookies_from(&session)
        .json(json!({}))
        .await;
    let body: Value = setup.json();
    let code = code_for(body["secret"].as_str().expect("secret"), "alice", 0);
    let confirmed = app
        .put("/account/security/totp")
        .with_cookies_from(&setup)
        .json(json!({ "code": code }))
        .await;
    confirmed.assert_ok();

    the_provider_still_ends(&app, &account, &confirmed).await;
}

#[laravel::test(app = support::app)]
async fn a_new_password_keeps_the_tie_to_the_provider(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let session = signed_in_over_the_provider(&app, &account).await;

    let changed = app
        .put("/account/password")
        .with_cookies_from(&session)
        .from("/account/security")
        .json(json!({
            "currentPassword": support::PASSWORD,
            "newPassword": "another long password",
        }))
        .await;
    changed.assert_redirect_to("/account/security");

    let sessions = cloud(&app).await.identity.sessions.clone();
    let listed = sessions.list(account.user.id).await.expect("sessions");
    assert_eq!(listed.len(), 1);
    assert!(listed[0].is_sso);
    let ended = sessions.end_for_subject(ISSUER, Some("alice-there"), None);
    assert_eq!(ended.await.expect("ended"), 1);
    app.get("/files")
        .with_cookies_from(&changed)
        .await
        .assert_redirect_to("/login");
}

#[laravel::test(app = support::app)]
async fn a_passkey_added_later_keeps_the_tie_to_the_provider(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let session = signed_in_over_the_provider(&app, &account).await;
    let mut authenticator = SoftPasskey::new(true);

    let added = register(&app, &session, &mut authenticator, "Laptop").await;
    added.assert_redirect_to("/account/security");

    the_provider_still_ends(&app, &account, &added).await;
}
