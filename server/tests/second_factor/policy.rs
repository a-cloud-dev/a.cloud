use laravel::testing::prelude::*;
use serde_json::json;

use crate::second_factor::helpers::{cloud, enrol};
use crate::support;

async fn set_policy(app: &Application, admin: &app::support::Account, policy: &str) {
    app.put("/admin/sso/settings")
        .acting_as(admin)
        .with_session(support::confirmed())
        .json(json!({ "ssoOnly": false, "twoFactorPolicy": policy }))
        .await
        .assert_redirect();
}

#[laravel::test(app = support::app)]
async fn a_policy_for_administrators_sends_only_them_to_set_a_factor_up(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "alice", false).await;
    cloud(&app)
        .await
        .identity
        .policy
        .set_two_factor(acloud_core::identity::TwoFactorPolicy::Admins)
        .await
        .expect("policy");

    app.get("/files")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/account/security");
    app.get("/account/security")
        .acting_as(&admin)
        .await
        .assert_ok();
    app.get("/files").acting_as(&member).await.assert_ok();
    let page = app.get("/account/security").acting_as(&admin).await;
    page.assert_inertia().equals("security.mustEnroll", true);
    app.put("/admin/sso/settings")
        .acting_as(&admin)
        .with_session(support::confirmed())
        .json(json!({ "ssoOnly": false, "twoFactorPolicy": "off" }))
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn a_policy_for_everyone_is_met_by_enrolling_and_can_be_relaxed_again(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "alice", false).await;
    enrol(&app, &admin).await;
    set_policy(&app, &admin, "all").await;

    app.get("/files")
        .acting_as(&member)
        .await
        .assert_redirect_to("/account/security");
    enrol(&app, &member).await;
    app.get("/files").acting_as(&member).await.assert_ok();
    set_policy(&app, &admin, "optional").await;
    assert!(cloud(&app).await.identity.policy.two_factor().await.is_ok());
}

#[laravel::test(app = support::app)]
async fn only_administrators_change_the_policy(app: Application) {
    let member = support::member(&app, "alice", false).await;

    app.put("/admin/sso/settings")
        .acting_as(&member)
        .with_session(support::confirmed())
        .json(json!({ "ssoOnly": false, "twoFactorPolicy": "off" }))
        .await
        .assert_forbidden();
}
