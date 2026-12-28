#![expect(clippy::expect_used)]
use crate::support;
use acloud_core::Cloud;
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

#[laravel::test(app = support::app)]
async fn a_guest_learns_only_whether_the_marks_they_hold_still_stand(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let login = signed_in(&app).await;
    let own = asked(&app, &login, &[]).await;
    let mark = mark_in(&own);
    assert_eq!(own["signIn"]["person"], alice.user.id);
    assert_eq!(own["apps"]["notes"]["reach"], "gone");

    let guest = app.get("/login").await;
    let foreign = "f".repeat(64);
    let seen = asked(&app, &guest, &[&mark, &foreign, "no mark"]).await;

    assert_eq!(seen["signIn"], Value::Null);
    assert_eq!(seen["standing"], json!([mark]));
    assert_eq!(seen["apps"], json!({}));
}

#[laravel::test(app = support::app)]
async fn a_sign_in_that_was_ended_stands_no_longer(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let login = signed_in(&app).await;
    let mark = mark_in(&asked(&app, &login, &[]).await);
    let cloud = app.resolve::<Cloud>().await;
    let ended = cloud.identity.sessions.end_others(alice.user.id, None);
    ended.await.expect("ended");

    let seen = asked(&app, &login, &[&mark]).await;

    assert_eq!(seen["signIn"], Value::Null);
    assert_eq!(seen["standing"], json!([]));
}

#[laravel::test(app = support::app)]
async fn a_new_password_ends_other_sign_ins_and_not_the_one_that_chose_it(app: Application) {
    support::member(&app, "alice", false).await;
    let login = signed_in(&app).await;
    let elsewhere = signed_in(&app).await;
    let mark = mark_in(&asked(&app, &login, &[]).await);
    let other = mark_in(&asked(&app, &elsewhere, &[]).await);
    assert_ne!(mark, other);

    let changed = app
        .put("/account/password")
        .with_cookies_from(&login)
        .json(json!({"currentPassword": support::PASSWORD, "newPassword": "another long password"}))
        .await;
    let seen = asked(&app, &changed, &[&mark, &other]).await;

    assert_eq!(seen["standing"], json!([mark]));
    assert_ne!(mark_in(&seen), mark);
    let guest = app.get("/login").await;
    assert_eq!(asked(&app, &guest, &[&mark]).await["standing"], json!([]));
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
