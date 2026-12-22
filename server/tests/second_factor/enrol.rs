use laravel::testing::prelude::*;
use serde_json::json;

use crate::second_factor::helpers::{code_for, enrol};
use crate::support;

#[laravel::test(app = support::app)]
async fn an_authenticator_needs_a_valid_code_before_it_counts_and_returns_ten_recovery_codes(
    app: Application,
) {
    let account = support::member(&app, "alice", false).await;
    let login = crate::second_factor::helpers::password_login(&app, "alice").await;
    let setup = app
        .post("/account/security/totp")
        .with_cookies_from(&login)
        .json(json!({}))
        .await;
    setup.assert_ok();
    let body = setup.json();
    assert!(
        body["qrDataUri"]
            .as_str()
            .expect("qr")
            .starts_with("data:image/svg+xml;base64,")
    );
    assert!(
        body["otpauthUrl"]
            .as_str()
            .expect("url")
            .starts_with("otpauth://totp/")
    );
    let secret = body["secret"].as_str().expect("secret");

    app.put("/account/security/totp")
        .with_cookies_from(&login)
        .json(json!({ "code": "000000" }))
        .await
        .assert_status(422);
    let cloud = crate::second_factor::helpers::cloud(&app).await;
    assert!(
        !cloud
            .identity
            .factors
            .has_factor(account.user.id)
            .await
            .expect("factor")
    );

    let code = code_for(secret, "alice", 0);
    let done = app
        .put("/account/security/totp")
        .with_cookies_from(&login)
        .json(json!({ "code": code }))
        .await;
    done.assert_ok();
    assert_eq!(done.json()["codes"].as_array().map(Vec::len), Some(10));
    assert!(
        cloud
            .identity
            .factors
            .has_factor(account.user.id)
            .await
            .expect("factor")
    );
    app.post("/account/security/totp")
        .with_cookies_from(&done)
        .json(json!({}))
        .await
        .assert_status(422);
}

#[laravel::test(app = support::app)]
async fn the_secret_is_stored_encrypted_and_never_shown_again(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let enrolled = enrol(&app, &account).await;
    let cloud = crate::second_factor::helpers::cloud(&app).await;

    let state = cloud
        .identity
        .factors
        .totp(account.user.id)
        .await
        .expect("state")
        .expect("totp");

    assert!(!state.sealed_secret.contains(&enrolled.secret));
    let page = app.get("/account/security").acting_as(&account).await;
    page.assert_ok();
    assert!(!page.text().contains(&enrolled.secret));
    page.assert_inertia().equals("security.totpEnabled", true);
}
