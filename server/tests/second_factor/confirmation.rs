use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::second_factor::helpers::{cloud, code_for, enrol, password_login, stale_session};
use crate::support;

async fn delete_totp(app: &Application, session: &TestResponse) -> TestResponse {
    app.delete("/account/security/totp")
        .with_cookies_from(session)
        .from("/account/security")
        .await
}

#[laravel::test(app = support::app)]
async fn a_fresh_sign_in_may_turn_protection_off_and_a_stale_session_may_not(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let enrolled = enrol(&app, &account).await;
    let stale = stale_session(&app, &enrolled.session).await;

    delete_totp(&app, &stale)
        .await
        .assert_invalid_messages(&[("confirmation", "confirmation_required")]);
    assert!(
        cloud(&app)
            .await
            .identity
            .factors
            .has_factor(account.user.id)
            .await
            .expect("factor")
    );
    app.post("/account/security/recovery-codes")
        .with_cookies_from(&stale)
        .json(json!({}))
        .await
        .assert_status(422);
    app.post("/account/security/passkeys/options")
        .with_cookies_from(&stale)
        .json(json!({}))
        .await
        .assert_status(422);
}

#[laravel::test(app = support::app)]
async fn confirming_with_the_password_a_code_or_a_recovery_code_unlocks_for_a_while(
    app: Application,
) {
    let account = support::member(&app, "alice", false).await;
    let enrolled = enrol(&app, &account).await;
    let stale = stale_session(&app, &enrolled.session).await;

    let wrong = app
        .post("/account/security/confirm")
        .with_cookies_from(&stale)
        .json(json!({ "currentPassword": "wrong password" }))
        .await;
    wrong.assert_status(422);
    delete_totp(&app, &wrong)
        .await
        .assert_invalid(&["confirmation"]);

    let by_password = app
        .post("/account/security/confirm")
        .with_cookies_from(&stale)
        .json(json!({ "currentPassword": support::PASSWORD }))
        .await;
    by_password.assert_status(204);
    app.post("/account/security/recovery-codes")
        .with_cookies_from(&by_password)
        .json(json!({}))
        .await
        .assert_ok();

    let again = stale_session(&app, &enrolled.session).await;
    let code = code_for(&enrolled.secret, "alice", 0);
    let by_code = app
        .post("/account/security/confirm")
        .with_cookies_from(&again)
        .json(json!({ "code": code }))
        .await;
    by_code.assert_status(204);
    delete_totp(&app, &by_code).await.assert_redirect_back();
}

#[laravel::test(app = support::app)]
async fn confirming_by_recovery_code_works_and_guessing_is_throttled(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let enrolled = enrol(&app, &account).await;
    let stale = stale_session(&app, &enrolled.session).await;
    let ok = app
        .post("/account/security/confirm")
        .with_cookies_from(&stale)
        .json(json!({ "code": enrolled.codes[0] }))
        .await;
    ok.assert_status(204);

    let other = stale_session(&app, &enrolled.session).await;
    for _ in 0..5 {
        app.post("/account/security/confirm")
            .with_cookies_from(&other)
            .json(json!({ "code": "11111111" }))
            .await
            .assert_status(422);
    }
    let blocked = app
        .post("/account/security/confirm")
        .with_cookies_from(&other)
        .json(json!({ "code": enrolled.codes[1] }))
        .await;
    blocked.assert_status(422);
}

#[laravel::test(app = support::app)]
async fn a_session_that_only_just_signed_in_counts_as_confirmed(app: Application) {
    let account = support::member(&app, "alice", false).await;
    enrol(&app, &account).await;
    let first = password_login(&app, "alice").await;
    let code =
        crate::second_factor::helpers::code_for(&enrol_secret(&app, &account).await, "alice", 0);
    let done = app
        .post("/login/challenge")
        .with_cookies_from(&first)
        .form([("code", code.as_str())])
        .await;
    done.assert_authenticated();

    delete_totp(&app, &done).await.assert_redirect_back();
}

async fn enrol_secret(app: &Application, account: &app::support::Account) -> String {
    let cloud = cloud(app).await;
    let state = cloud
        .identity
        .factors
        .totp(account.user.id)
        .await
        .expect("state")
        .expect("totp");
    app::identity::vault::open(&state.sealed_secret).expect("secret")
}
