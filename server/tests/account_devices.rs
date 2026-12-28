use laravel::testing::prelude::*;

use crate::support;

#[laravel::test(app = support::app)]
async fn a_password_for_a_phone_comes_as_a_code_the_nextcloud_app_scans(app: Application) {
    support::member(&app, "alice", false).await;
    let login = app
        .post("/login")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await;

    let phone = app
        .post("/account/apps")
        .with_cookies_from(&login)
        .json(serde_json::json!({"name": "Phone", "phone": true}))
        .await;
    let other = app
        .post("/account/apps")
        .with_cookies_from(&login)
        .json(serde_json::json!({"name": "Laptop"}))
        .await;

    phone.assert_status(201);
    let code = phone.json()["qr"].clone();
    assert!(
        code.as_str()
            .is_some_and(|code| code.starts_with("data:image/svg+xml;base64,"))
    );
    assert!(other.json()["qr"].is_null());
}
