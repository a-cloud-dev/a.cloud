use app::identity::totp;
use serde_json::{Value, json};
use webauthn_authenticator_rs::WebauthnAuthenticator;
use webauthn_authenticator_rs::softpasskey::SoftPasskey;

use crate::client::{Reply, Request};
use crate::overlap::held::{Held, is_let_in, sign_in, started};
use crate::running::{HOST, PASSWORD, Running};

const NO_PICTURE: &str = "this is not a picture";

fn origin() -> url::Url {
    url::Url::parse(&format!("https://{HOST}")).expect("origin")
}

async fn asked(server: &mut Running, request: Request) -> Value {
    let (status, body) = server.send(request).await;
    assert_eq!(status, 200, "{body}");
    serde_json::from_str(&body).expect("json")
}

async fn with_passkey(server: &mut Running) -> SoftPasskey {
    let mut passkey = SoftPasskey::new(true);
    let options = Request::post("/account/security/passkeys/options").json(&json!({}));
    let challenge = serde_json::from_value(asked(server, options).await).expect("options");
    let credential = passkey
        .do_registration(origin(), challenge)
        .expect("registration");
    let kept = Request::post("/account/security/passkeys")
        .json(&json!({"name": "Laptop", "credential": credential}));
    assert_eq!(server.send(kept).await.0, 302);
    passkey
}

async fn assertion(server: &mut Running, passkey: &mut SoftPasskey, from: Request) -> Value {
    let challenge = serde_json::from_value(asked(server, from).await).expect("options");
    let signed = passkey
        .do_authentication(origin(), challenge)
        .expect("assertion");
    serde_json::to_value(signed).expect("json")
}

async fn let_in(server: &mut Running, replies: [Reply; 2]) -> usize {
    let mut count = 0;
    for reply in replies {
        let cookies = reply
            .cookies
            .iter()
            .filter_map(|cookie| cookie.split(';').next()?.split_once('='))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        count += usize::from(is_let_in(server, &cookies).await);
    }
    count
}

async fn with_recovery_codes(server: &mut Running) -> Value {
    sign_in(server).await;
    let setup = Request::post("/account/security/totp").json(&json!({}));
    let secret = asked(server, setup).await["secret"]
        .as_str()
        .expect("secret")
        .to_owned();
    let now = u64::try_from(acloud_base::secret::unix_now()).expect("time");
    let code = totp::totp(&secret, "a.cloud", "root")
        .expect("totp")
        .generate(now)
        .to_string();
    let enrol = Request::new("PUT", "/account/security/totp").json(&json!({"code": code}));
    asked(server, enrol).await["codes"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_passkey_is_kept_also_when_another_request_ends_while_it_is_made() {
    let mut server = started().await;
    let mut passkey = SoftPasskey::new(true);

    let held = Held::open(&server, "/account/avatar", NO_PICTURE).await;
    let options = Request::post("/account/security/passkeys/options").json(&json!({}));
    let challenge = serde_json::from_value(asked(&mut server, options).await).expect("options");
    assert_eq!(held.end().await.status, 422);

    let credential = passkey
        .do_registration(origin(), challenge)
        .expect("registration");
    let kept = Request::post("/account/security/passkeys")
        .json(&json!({"name": "Laptop", "credential": credential}));
    assert_eq!(server.send(kept).await.0, 302);
    let confirm = Request::post("/account/security/confirm/passkey/options").json(&json!({}));
    asked(&mut server, confirm).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_used_confirmation_with_a_passkey_does_not_come_back_with_a_late_request() {
    let mut server = started().await;
    let mut passkey = with_passkey(&mut server).await;
    let options = Request::post("/account/security/confirm/passkey/options").json(&json!({}));
    let signed = assertion(&mut server, &mut passkey, options).await;
    let confirm = || Request::post("/account/security/confirm/passkey").json(&signed);

    let held = Held::open(&server, "/account/avatar", NO_PICTURE).await;
    assert_eq!(server.send(confirm()).await.0, 204);
    assert_eq!(held.end().await.status, 422);

    assert_eq!(server.send(confirm()).await.0, 422);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_answer_of_a_passkey_signs_in_once_also_when_it_is_sent_twice_at_once() {
    let mut server = started().await;
    let mut passkey = with_passkey(&mut server).await;
    server.cookies.clear();
    let options = Request::post("/login/passkey/options").json(&json!({"login": "root"}));
    let signed = assertion(&mut server, &mut passkey, options)
        .await
        .to_string();

    let first = Held::open(&server, "/login/passkey", &signed).await;
    let second = Held::open(&server, "/login/passkey", &signed).await;
    let replies = [first.end().await, second.end().await];

    assert_eq!(let_in(&mut server, replies).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_password_is_followed_by_one_sign_in_also_with_two_valid_codes_at_once() {
    let mut server = started().await;
    let codes = with_recovery_codes(&mut server).await;
    server.cookies.clear();
    let login = Request::post("/login").json(&json!({"login": "root", "password": PASSWORD}));
    assert_eq!(server.send(login).await.0, 302);

    let answer = |index: usize| json!({"code": codes[index]}).to_string();
    let first = Held::open(&server, "/login/challenge", &answer(0)).await;
    let second = Held::open(&server, "/login/challenge", &answer(1)).await;
    let replies = [first.end().await, second.end().await];

    assert_eq!(let_in(&mut server, replies).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_code_confirms_once_also_when_it_is_sent_twice_at_once() {
    let mut server = started().await;
    let codes = with_recovery_codes(&mut server).await;
    let body = json!({"code": codes[0]}).to_string();

    let first = Held::open(&server, "/account/security/confirm", &body).await;
    let second = Held::open(&server, "/account/security/confirm", &body).await;
    let mut answers = [first.end().await.status, second.end().await.status];
    answers.sort_unstable();

    assert_eq!(answers, [204, 422]);
}
