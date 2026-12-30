use app::support::Account;
use laravel::Application;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

use crate::support;

const BROWSER: &str = "acloud_browser";
const PAUSED: &[(&str, &str)] = &[("login", "password_paused")];
const HOME: [u8; 4] = [192, 0, 2, 10];
const ELSEWHERE: [u8; 4] = [192, 0, 2, 99];

async fn sign_in(app: &Application, from: [u8; 4], login: &str) -> TestResponse {
    app.post("/login")
        .with_ip(from)
        .form([("login", login), ("password", support::PASSWORD)])
        .await
}

async fn sign_in_with(app: &Application, from: [u8; 4], browser: &str) -> TestResponse {
    app.post("/login")
        .with_ip(from)
        .cookie(BROWSER, browser)
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
}

async fn strangers_guess(app: &Application, login: &str) {
    for number in 1..=30u8 {
        app.post("/login")
            .with_ip([198, 51, 100, number])
            .form([("login", login), ("password", "guess")])
            .await
            .assert_invalid_messages(&[("login", "credentials_invalid")]);
    }
}

fn browser_of(response: &TestResponse) -> String {
    response.cookie(BROWSER).expect("a browser cookie")
}

#[laravel::test(app = support::app)]
async fn strangers_cannot_lock_out_a_browser_or_network_used_before(app: Application) {
    let _clock = app.freeze_time();
    let account = support::member(&app, "alice", false).await;
    let browser = browser_of(&sign_in(&app, HOME, "alice").await);

    strangers_guess(&app, "alice").await;

    sign_in(&app, ELSEWHERE, "alice")
        .await
        .assert_invalid_messages(PAUSED)
        .assert_guest();
    sign_in(&app, HOME, "alice")
        .await
        .assert_authenticated_as(&account);
    sign_in_with(&app, ELSEWHERE, &browser)
        .await
        .assert_authenticated_as(&account);
}

#[laravel::test(app = support::app)]
async fn a_name_nobody_has_is_paused_with_the_same_words(app: Application) {
    let _clock = app.freeze_time();

    strangers_guess(&app, "nobody").await;

    sign_in(&app, ELSEWHERE, "Nobody")
        .await
        .assert_invalid_messages(PAUSED);
}

#[laravel::test(app = support::app)]
async fn a_right_password_alone_makes_no_place_known(app: Application) {
    let _clock = app.freeze_time();
    let account = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let factors = &cloud.identity.factors;
    factors
        .begin_totp(account.user.id, "sealed")
        .await
        .expect("begun");
    factors
        .confirm_totp(account.user.id, 1)
        .await
        .expect("confirmed");

    let half = sign_in(&app, HOME, "alice").await;
    half.assert_redirect_to("/login/challenge");
    assert_eq!(half.cookie(BROWSER), None);
    strangers_guess(&app, "alice").await;

    sign_in(&app, HOME, "alice")
        .await
        .assert_invalid_messages(PAUSED);
}

#[laravel::test(app = support::app)]
async fn one_browser_is_known_to_each_account_that_signed_in_with_it(app: Application) {
    let _clock = app.freeze_time();
    let alice = support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let browser = browser_of(&sign_in(&app, HOME, "alice").await);
    let second = app
        .post("/login")
        .with_ip(HOME)
        .cookie(BROWSER, &browser)
        .form([("login", "bob"), ("password", support::PASSWORD)])
        .await;
    assert_eq!(browser_of(&second), browser);

    strangers_guess(&app, "alice").await;

    sign_in_with(&app, ELSEWHERE, &browser)
        .await
        .assert_authenticated_as(&alice);
}

#[laravel::test(app = support::app)]
async fn signing_out_everywhere_else_forgets_the_other_browsers(app: Application) {
    let _clock = app.freeze_time();
    let account = support::member(&app, "alice", false).await;
    let other = browser_of(&sign_in(&app, HOME, "alice").await);
    let mine = sign_in(&app, [192, 0, 2, 20], "alice").await;
    let ended = app
        .delete("/account/sessions")
        .with_ip([192, 0, 2, 20])
        .with_cookies_from(&mine)
        .await;
    let kept = browser_of(ended.assert_redirect());

    strangers_guess(&app, "alice").await;

    sign_in_with(&app, ELSEWHERE, &other)
        .await
        .assert_invalid_messages(PAUSED);
    sign_in(&app, HOME, "alice")
        .await
        .assert_invalid_messages(PAUSED);
    sign_in_with(&app, ELSEWHERE, &kept)
        .await
        .assert_authenticated_as(&account);
}

fn behind_a_proxy() -> Application {
    support::app_with_envs([("TRUSTED_PROXIES", "10.0.0.1")])
}

async fn through_the_proxy(app: &Application, forwarded: &str) -> TestResponse {
    app.post("/login")
        .with_ip([10, 0, 0, 1])
        .header("x-forwarded-for", forwarded)
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
}

#[laravel::test(app = behind_a_proxy)]
async fn a_forged_forwarded_address_makes_no_place_known(app: Application) {
    let _clock = app.freeze_time();
    let account: Account = support::member(&app, "alice", false).await;
    through_the_proxy(&app, "203.0.113.50, 192.0.2.10")
        .await
        .assert_authenticated_as(&account);

    strangers_guess(&app, "alice").await;

    through_the_proxy(&app, "203.0.113.50")
        .await
        .assert_invalid_messages(PAUSED);
    app.post("/login")
        .with_ip(ELSEWHERE)
        .header("x-forwarded-for", "192.0.2.10")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_invalid_messages(PAUSED);
    through_the_proxy(&app, "192.0.2.10")
        .await
        .assert_authenticated_as(&account);
}

fn over_https() -> Application {
    support::app_with_envs([("APP_URL", "https://cloud.test")])
}

#[laravel::test(app = over_https)]
async fn the_browser_cookie_tells_nothing_and_stays_with_this_host(app: Application) {
    support::member(&app, "alice", false).await;
    let signed_in = sign_in(&app, HOME, "alice").await;

    let header = signed_in
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|value| value.starts_with("__Host-acloud_browser="))
        .expect("the browser cookie")
        .to_owned();
    for expected in [
        "HttpOnly",
        "Secure",
        "SameSite=Lax",
        "Path=/",
        "Max-Age=7776000",
    ] {
        assert!(
            header.contains(expected),
            "{expected} is missing in {header}"
        );
    }
    let value = signed_in.cookie("__Host-acloud_browser").expect("value");
    assert_eq!(value.len(), 48);
    assert!(!header.contains("alice"), "{header}");
    assert!(!header.contains(&value), "{header}");
}

#[laravel::test(app = support::app)]
async fn signing_out_everywhere_hands_this_browser_a_new_secret(app: Application) {
    let _clock = app.freeze_time();
    let account = support::member(&app, "alice", false).await;
    let old = browser_of(&sign_in(&app, HOME, "alice").await);

    let ended = app
        .delete("/account/sessions")
        .with_ip(HOME)
        .cookie(BROWSER, &old)
        .acting_as(&account)
        .await;
    let new = browser_of(&ended);
    assert_ne!(new, old);

    strangers_guess(&app, "alice").await;

    sign_in_with(&app, ELSEWHERE, &old)
        .await
        .assert_invalid_messages(PAUSED);
    sign_in_with(&app, ELSEWHERE, &new)
        .await
        .assert_authenticated_as(&account);
}

#[laravel::test(app = support::app)]
async fn a_known_browser_that_is_paused_hears_no_time_that_may_be_wrong(app: Application) {
    let _clock = app.freeze_time();
    support::member(&app, "alice", false).await;
    let browser = browser_of(&sign_in(&app, HOME, "alice").await);
    for number in 1..=30u8 {
        app.post("/login")
            .with_ip([198, 51, 100, number])
            .cookie(BROWSER, &browser)
            .form([("login", "alice"), ("password", "guess")])
            .await
            .assert_invalid_messages(&[("login", "credentials_invalid")]);
    }

    sign_in_with(&app, ELSEWHERE, &browser)
        .await
        .assert_invalid_messages(PAUSED);
}
