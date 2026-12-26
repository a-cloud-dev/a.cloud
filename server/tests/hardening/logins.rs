use acloud_core::Cloud;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

fn fresh() -> serde_json::Value {
    serde_json::json!({ "identity": { "confirmed": acloud_base::secret::unix_now() } })
}

async fn alive(app: &Application, session: &TestResponse) -> bool {
    app.get("/files")
        .with_cookies_from(session)
        .await
        .header("location")
        .is_none()
}

async fn remembered_login(app: &Application) -> TestResponse {
    let response = app
        .post("/login")
        .form([
            ("login", "alice"),
            ("password", support::PASSWORD),
            ("remember", "1"),
        ])
        .await;
    response.assert_authenticated();

    response
}

#[laravel::test(app = support::app)]
async fn a_remembered_login_stops_working_when_a_second_factor_is_added(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let session = remembered_login(&app).await;
    let cloud = app.resolve::<Cloud>().await;
    assert!(alive(&app, &session).await);

    cloud
        .identity
        .passkeys
        .add(account.user.id, b"credential", "Laptop", "{}")
        .await
        .expect("passkey");

    assert!(!alive(&app, &session).await);
}

#[laravel::test(app = support::app)]
async fn app_passwords_and_login_flows_need_a_fresh_confirmation(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;

    let refused = app
        .post("/account/apps")
        .acting_as(&account)
        .json(json!({ "name": "phone" }))
        .await;
    refused.assert_status(422);
    assert_eq!(refused.json()["code"], "confirmation_required");
    app.post("/account/apps")
        .acting_as(&account)
        .with_session(fresh())
        .json(json!({ "name": "phone" }))
        .await
        .assert_status(201);

    let flow = cloud
        .tokens
        .start_flow("Desktop", "192.0.2.1")
        .await
        .expect("flow");
    let refused = app
        .post(format!("/login/flow/{}", flow.login_token))
        .acting_as(&account)
        .await;
    refused.assert_invalid_messages(&[("confirmation", "confirmation_required")]);
    app.post(format!("/login/flow/{}", flow.login_token))
        .acting_as(&account)
        .with_session(fresh())
        .await
        .assert_redirect();
}

#[laravel::test(app = support::app)]
async fn a_policy_that_would_lock_out_its_author_is_refused_with_the_reason(app: Application) {
    let admin = support::member(&app, "root", true).await;

    let refused = app
        .put("/admin/sso/settings")
        .acting_as(&admin)
        .from("/admin/sso")
        .json(json!({ "ssoOnly": false, "twoFactorPolicy": "all" }))
        .await;
    refused.assert_status(422);
    assert_eq!(refused.json()["code"], "enroll_first");
    let cloud = app.resolve::<Cloud>().await;
    assert_eq!(
        cloud.identity.policy.two_factor().await.expect("policy"),
        acloud_core::identity::TwoFactorPolicy::Optional
    );
}

#[laravel::test(app = support::app)]
async fn enrolling_a_factor_needs_a_fresh_confirmation(app: Application) {
    support::member(&app, "alice", false).await;
    let login = app
        .post("/login")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await;

    let stale = app
        .post("/account/security/totp")
        .with_cookies_from(&login)
        .with_session(json!({ "identity": { "confirmed": 1 } }))
        .json(json!({}))
        .await;

    stale.assert_status(422);
    assert_eq!(stale.json()["code"], "confirmation_required");
}
