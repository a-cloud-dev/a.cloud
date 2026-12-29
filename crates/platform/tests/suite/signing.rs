use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::json;

use crate::harness::Env;
use crate::servers::{VALUE, approve, entry, get, in_my_network, step};
use crate::web::{OWN, Web};

pub fn claims(after: Duration) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    json!({"exp": (now + after).as_secs()}).to_string()
}

pub fn hours(count: u64) -> Duration {
    Duration::from_secs(count * 60 * 60)
}

pub async fn keyed() -> (Web, Env) {
    let (web, env) = in_my_network().await;
    approve(&env, &entry(&web, OWN, true)).await;
    let beside = format!("{OWN}:{}", web.port);
    let kept = step(&env, &["secret-set", "key", VALUE, &beside]).await;
    assert_eq!(kept, "ok:");
    let signing = step(&env, &["secret-set", "ticket_key", VALUE, ""]).await;
    assert_eq!(signing, "ok:");
    (web, env)
}

fn payload(token: &str) -> String {
    use base64::Engine;
    let part = token.split('.').nth(1).unwrap_or_default();
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(part)
        .unwrap();
    String::from_utf8(bytes).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_declared_signing_key_gives_a_token_with_a_bounded_lifetime() {
    let (_web, env) = keyed().await;

    let token = step(&env, &["sign-jwt", "ticket_key", &claims(hours(1))]).await;
    for refused in [claims(Duration::ZERO), claims(hours(7)), "{}".to_owned()] {
        let line = step(&env, &["sign-jwt", "ticket_key", &refused]).await;
        assert!(line.starts_with("err:invalid:"), "{line}");
    }

    assert!(token.starts_with("ok:") && token.split('.').count() == 3);
    assert!(!token.contains(VALUE));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_typed_for_a_server_gives_no_token_and_says_what_to_add() {
    let (_web, env) = keyed().await;

    let line = step(&env, &["sign-jwt", "key", &claims(hours(1))]).await;

    assert!(line.starts_with("err:invalid:"), "{line}");
    assert!(
        line.contains("Declare [signing.key] in plugin.toml"),
        "{line}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_claims_that_were_checked_are_signed() {
    let (_web, env) = keyed().await;
    let late = claims(hours(1));
    let doubled = format!(r#"{{"exp":99999999999,{}"#, &late[1..]);

    let line = step(&env, &["sign-jwt", "ticket_key", &doubled]).await;

    let token = line.trim_start_matches("ok:");
    assert_eq!(payload(token), late, "{line}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signing_key_is_long_and_is_never_sent_itself() {
    let (web, env) = keyed().await;

    let short = step(&env, &["secret-set", "ticket_key", "too-short", ""]).await;
    let bound = step(
        &env,
        &[
            "secret-set",
            "ticket_key",
            VALUE,
            &format!("{OWN}:{}", web.port),
        ],
    )
    .await;
    let unnamed = step(&env, &["secret-set", "other", VALUE, ""]).await;
    let sent = get(
        &env,
        &web.url(OWN, "/"),
        &["authorization=bearer:ticket_key"],
    )
    .await;

    for line in [short, bound, unnamed] {
        assert!(line.starts_with("err:invalid:"), "{line}");
    }
    assert_eq!(sent, "err:denied:");
    assert!(web.seen().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signed_pass_goes_only_to_the_server_the_key_is_for() {
    let (web, env) = keyed().await;
    let declared = web.url("api.example.test", "/");

    for name in ["key", "ticket_key"] {
        let header = format!("authorization=signed:{name}|{}", claims(hours(1)));
        let reached = get(&env, &web.url(OWN, "/"), &[&header]).await;
        let elsewhere = get(&env, &declared, &[&header]).await;
        assert_eq!(reached, "ok:200|hello", "{name}");
        assert_eq!(elsewhere, "err:denied:", "{name}");
    }
    let late = format!("authorization=signed:ticket_key|{}", claims(hours(7)));
    let refused = get(&env, &web.url(OWN, "/"), &[&late]).await;

    assert!(refused.starts_with("err:invalid:"), "{refused}");
    let seen = web.seen();
    assert_eq!(seen.len(), 2);
    for request in seen {
        assert!(request.head.contains("authorization: Bearer ey"));
        assert!(!request.head.contains(VALUE));
    }
}
