#![expect(clippy::expect_used)]
use crate::support;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn asked(app: &Application, by: &TestResponse, sign_ins: &[&str]) -> Value {
    let asked = json!({"signIns": sign_ins, "apps": ["notes"]});
    let answer = app
        .post("/device-stores")
        .with_cookies_from(by)
        .json(asked)
        .await;
    answer.assert_ok();
    serde_json::from_str(&answer.text()).expect("the answer")
}

async fn signed_in(app: &Application) -> TestResponse {
    app.post("/login")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
}

fn mark_in(answer: &Value) -> String {
    answer["signIn"]["mark"]
        .as_str()
        .expect("a mark")
        .to_owned()
}

async fn ends_with(app: &Application, by: &TestResponse, marks: &[&str]) -> Value {
    asked(app, by, marks).await["ended"].clone()
}

#[laravel::test(app = support::app)]
async fn a_guest_learns_only_which_of_the_marks_they_hold_were_ended(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let login = signed_in(&app).await;
    let own = asked(&app, &login, &[]).await;
    let mark = mark_in(&own);
    assert_eq!(own["signIn"]["person"], alice.user.id);
    assert_eq!(own["apps"]["notes"]["reach"], "gone");

    let guest = app.get("/login").await;
    let foreign = "f".repeat(64);
    let marks = [mark.as_str(), &foreign, "no mark"];
    let seen = asked(&app, &guest, &marks).await;
    assert_eq!(seen["signIn"], Value::Null);
    assert_eq!(seen["ended"], json!([]));
    assert_eq!(seen["apps"], json!({}));

    app.post("/logout").with_cookies_from(&login).await;
    assert_eq!(ends_with(&app, &guest, &marks).await, json!([mark]));
}

#[laravel::test(app = support::app)]
async fn ending_the_others_on_the_account_page_says_so_for_them_alone(app: Application) {
    support::member(&app, "alice", false).await;
    let login = signed_in(&app).await;
    let elsewhere = signed_in(&app).await;
    let mark = mark_in(&asked(&app, &login, &[]).await);
    let other = mark_in(&asked(&app, &elsewhere, &[]).await);

    app.delete("/account/sessions")
        .with_cookies_from(&login)
        .await;

    let seen = asked(&app, &elsewhere, &[&mark, &other]).await;
    assert_eq!(seen["signIn"], Value::Null);
    assert_eq!(seen["ended"], json!([other]));
}

#[laravel::test(app = support::app)]
async fn a_new_password_ends_no_store_here_or_elsewhere(app: Application) {
    support::member(&app, "alice", false).await;
    let login = signed_in(&app).await;
    let elsewhere = signed_in(&app).await;
    let mark = mark_in(&asked(&app, &login, &[]).await);
    let other = mark_in(&asked(&app, &elsewhere, &[]).await);

    let changed = app
        .put("/account/password")
        .with_cookies_from(&login)
        .json(json!({"currentPassword": support::PASSWORD, "newPassword": "another long password"}))
        .await;

    let seen = asked(&app, &changed, &[&mark, &other]).await;
    assert_eq!(mark_in(&seen), mark);
    assert_eq!(seen["ended"], json!([]));
    let there = asked(&app, &elsewhere, &[&other]).await;
    assert_eq!(there["signIn"], Value::Null);
    assert_eq!(there["ended"], json!([]));
}

#[laravel::test(app = support::app)]
async fn other_sites_and_endless_lists_are_refused(app: Application) {
    let ask = |many: usize| json!({"signIns": vec!["a"; many], "apps": []});
    app.post("/device-stores")
        .header("sec-fetch-site", "cross-site")
        .json(ask(1))
        .await
        .assert_forbidden();
    let long = app.post("/device-stores").json(ask(201)).await;
    assert_eq!(long.status().as_u16(), 422);
}
