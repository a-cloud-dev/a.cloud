use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

#[laravel::test(app = support::app)]
async fn current_password_guesses_are_throttled_even_for_the_right_password(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let session = app
        .post("/login")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await;
    let change = |password: &'static str| {
        app.put("/account/password")
            .with_cookies_from(&session)
            .from("/account/security")
            .json(json!({ "currentPassword": password, "newPassword": "another long password" }))
    };

    for _ in 0..10 {
        let wrong = change("wrong password").await;
        assert_eq!(wrong.json()["code"], "password_incorrect");
    }
    let right = change(support::PASSWORD).await;
    right.assert_status(422);
    assert_eq!(right.json()["code"], "throttled");
    let _ = account;
}

#[laravel::test(app = support::app)]
async fn one_address_cannot_spray_passwords_across_many_names(app: Application) {
    let _clock = app.freeze_time();
    support::member(&app, "alice", false).await;
    let mut last = None;
    for number in 0..45 {
        let name = format!("nobody{number}");
        last = Some(
            app.post("/login")
                .with_ip([203, 0, 113, 77])
                .form([("login", name.as_str()), ("password", "guess")])
                .await,
        );
    }

    last.expect("an answer")
        .assert_invalid_messages(&[("login", "login_throttled:60")]);
    app.post("/login")
        .with_ip([203, 0, 113, 78])
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_authenticated();
}

#[laravel::test(app = support::app)]
async fn many_addresses_cannot_guess_the_password_of_one_name(app: Application) {
    let _clock = app.freeze_time();
    support::member(&app, "alice", false).await;
    for number in 0..30u8 {
        app.post("/login")
            .with_ip([203, 0, 113, number + 1])
            .form([("login", "Alice"), ("password", "guess")])
            .await
            .assert_invalid_messages(&[("login", "credentials_invalid")]);
    }

    app.post("/login")
        .with_ip([198, 51, 100, 1])
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_invalid_messages(&[("login", "password_paused")])
        .assert_guest();
}

#[laravel::test(app = support::app)]
async fn one_address_cannot_fill_the_open_login_flows(app: Application) {
    let mut statuses = Vec::new();
    for _ in 0..25 {
        let response = app
            .post("/index.php/login/v2")
            .with_ip([203, 0, 113, 90])
            .await;
        statuses.push(response.status());
    }
    assert_eq!(statuses.iter().filter(|status| **status == 200).count(), 20);
    app.post("/index.php/login/v2")
        .with_ip([203, 0, 113, 91])
        .await
        .assert_ok();
}
