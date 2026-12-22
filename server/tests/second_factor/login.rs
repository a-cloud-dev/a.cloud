use laravel::testing::prelude::*;

use crate::second_factor::helpers::{cloud, code_for, enrol, password_login};
use crate::support;

#[laravel::test(app = support::app)]
async fn the_password_alone_no_longer_signs_in_and_the_code_completes_it(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let enrolled = enrol(&app, &account).await;
    let first = password_login(&app, "alice").await;
    first.assert_redirect_to("/login/challenge").assert_guest();
    app.get("/files")
        .with_cookies_from(&first)
        .await
        .assert_redirect_to("/login");
    app.get("/login/challenge")
        .with_cookies_from(&first)
        .await
        .assert_inertia()
        .component("auth/Challenge")
        .equals("challenge.hasTotp", true);

    let wrong = app
        .post("/login/challenge")
        .with_cookies_from(&first)
        .from("/login/challenge")
        .form([("code", "000000")])
        .await;
    wrong
        .assert_invalid_messages(&[("code", "code_invalid")])
        .assert_guest();

    let code = code_for(&enrolled.secret, "alice", 0);
    let done = app
        .post("/login/challenge")
        .with_cookies_from(&first)
        .form([("code", code.as_str())])
        .await;
    done.assert_redirect_to("/files")
        .assert_authenticated_as(&account);
    app.get("/files").with_cookies_from(&done).await.assert_ok();
}

#[laravel::test(app = support::app)]
async fn a_code_works_once_and_a_replay_in_a_new_sign_in_is_refused(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let enrolled = enrol(&app, &account).await;
    let code = code_for(&enrolled.secret, "alice", 0);
    let first = password_login(&app, "alice").await;
    app.post("/login/challenge")
        .with_cookies_from(&first)
        .form([("code", code.as_str())])
        .await
        .assert_authenticated();

    let second = password_login(&app, "alice").await;
    let replay = app
        .post("/login/challenge")
        .with_cookies_from(&second)
        .from("/login/challenge")
        .form([("code", code.as_str())])
        .await;

    replay
        .assert_invalid_messages(&[("code", "code_invalid")])
        .assert_guest();
    let next = code_for(&enrolled.secret, "alice", 30);
    app.post("/login/challenge")
        .with_cookies_from(&second)
        .form([("code", next.as_str())])
        .await
        .assert_authenticated_as(&account);
}

#[laravel::test(app = support::app)]
async fn guessing_codes_is_stopped_even_for_the_right_code(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let enrolled = enrol(&app, &account).await;
    let session = password_login(&app, "alice").await;
    for guess in ["111111", "222222", "333333", "444444", "555555"] {
        app.post("/login/challenge")
            .with_cookies_from(&session)
            .from("/login/challenge")
            .form([("code", guess)])
            .await
            .assert_invalid_messages(&[("code", "code_invalid")]);
    }

    let right = code_for(&enrolled.secret, "alice", 0);
    let late = app
        .post("/login/challenge")
        .with_cookies_from(&session)
        .from("/login/challenge")
        .form([("code", right.as_str())])
        .await;

    late.assert_invalid_messages(&[("code", "throttled")])
        .assert_guest();
    assert!(
        cloud(&app)
            .await
            .identity
            .factors
            .has_factor(account.user.id)
            .await
            .expect("factor")
    );
}

#[laravel::test(app = support::app)]
async fn recovery_codes_work_once_each(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let enrolled = enrol(&app, &account).await;
    let spoken = format!("{}-{}", &enrolled.codes[0][..8], &enrolled.codes[0][8..]);
    let first = password_login(&app, "alice").await;
    app.post("/login/challenge")
        .with_cookies_from(&first)
        .form([("code", spoken.as_str())])
        .await
        .assert_redirect_to("/files")
        .assert_authenticated_as(&account);

    let second = password_login(&app, "alice").await;
    app.post("/login/challenge")
        .with_cookies_from(&second)
        .from("/login/challenge")
        .form([("code", enrolled.codes[0].as_str())])
        .await
        .assert_invalid_messages(&[("code", "code_invalid")])
        .assert_guest();
    app.post("/login/challenge")
        .with_cookies_from(&second)
        .form([("code", enrolled.codes[1].as_str())])
        .await
        .assert_authenticated();
}

#[laravel::test(app = support::app)]
async fn a_session_planted_before_sign_in_does_not_become_the_signed_in_session(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let enrolled = enrol(&app, &account).await;
    let planted = app.get("/login").await;
    let first = app
        .post("/login")
        .with_cookies_from(&planted)
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await;
    let code = code_for(&enrolled.secret, "alice", 0);
    let done = app
        .post("/login/challenge")
        .with_cookies_from(&first)
        .form([("code", code.as_str())])
        .await;
    done.assert_authenticated();

    app.get("/files")
        .with_cookies_from(&planted)
        .await
        .assert_redirect_to("/login");
    app.get("/files")
        .with_cookies_from(&first)
        .await
        .assert_redirect_to("/login");
    app.get("/files").with_cookies_from(&done).await.assert_ok();
}
