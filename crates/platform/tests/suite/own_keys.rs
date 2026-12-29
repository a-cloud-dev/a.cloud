use acloud_core::testing::holds::audit_details;
use acloud_core::testing::plugin_secrets::secret_rows;
use acloud_core::testing::plugin_store::{copy_key, kept_key};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::dkim::{Dns, is_passing, letter_signed_by};
use crate::harness::{Env, NOTES};
use crate::servers::{VALUE, step};

async fn told(env: &Env, words: &[&str]) -> String {
    let line = step(env, words).await;
    line.strip_prefix("ok:")
        .unwrap_or_else(|| panic!("{words:?} {line}"))
        .to_owned()
}

fn bytes(hex: &str) -> Vec<u8> {
    let pairs = hex.as_bytes().chunks(2);
    pairs
        .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dkim_signature_passes_an_independent_verifier() {
    let env = Env::new().await;
    let public = told(&env, &["public-key", "mail-a"]).await;

    let message = letter_signed_by("mail-a", async |signed| {
        STANDARD.encode(bytes(&told(&env, &["sign", "mail-a", &signed]).await))
    })
    .await;
    let other = told(&env, &["public-key", "mail-b"]).await;

    assert!(is_passing(&message, &Dns::with("mail-a", &public)).await);
    assert!(
        !is_passing(
            &message.replace("Hello", "Hallo"),
            &Dns::with("mail-a", &public)
        )
        .await
    );
    assert!(!is_passing(&message, &Dns::with("mail-a", &other)).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_never_makes_a_key() {
    let env = Env::new().await;

    for _ in 0..2 {
        let line = step(&env, &["sign", "mail-a", "a letter"]).await;
        assert_eq!(line, "err:not-found:");
    }
    assert_eq!(told(&env, &["secret-is-set", "mail-a"]).await, "false");
}

#[tokio::test(flavor = "multi_thread")]
async fn first_asks_at_once_agree_on_one_key() {
    let env = Env::new().await;
    let words = ["public-key", "mail-a"];

    let (one, other, third) =
        tokio::join!(told(&env, &words), told(&env, &words), told(&env, &words));

    assert_eq!(one, other);
    assert_eq!(one, third);
    assert_eq!(told(&env, &words).await, one);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_key_signs_nothing_until_its_successor_is_asked_for() {
    let env = Env::new().await;
    let before = told(&env, &["public-key", "mail-a"]).await;

    told(&env, &["secret-remove", "mail-a"]).await;
    let line = step(&env, &["sign", "mail-a", "a letter"]).await;

    assert_eq!(line, "err:not-found:");
    assert_ne!(told(&env, &["public-key", "mail-a"]).await, before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_of_the_server_is_neither_typed_nor_used_for_tokens_or_sent() {
    let env = Env::new().await;
    told(&env, &["public-key", "mail-a"]).await;

    for words in [
        ["secret-set", "mail-a", VALUE, ""].as_slice(),
        &["sign-jwt", "mail-a", "{}"],
        &["sign", "ticket_key", "a letter"],
        &["public-key", "ticket_key"],
        &["public-key", "unnamed"],
    ] {
        let line = step(&env, words).await;
        assert!(line.starts_with("err:invalid:"), "{words:?} {line}");
    }
    for words in [
        ["sign", "unasked", "a letter"].as_slice(),
        &["public-key", "unasked"],
    ] {
        assert_eq!(step(&env, words).await, "err:denied:");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_private_half_lies_sealed_where_no_secret_is_read_from() {
    let env = Env::new().await;
    told(&env, &["public-key", "mail-a"]).await;

    let kept = kept_key(&env.cloud.db, NOTES, "mail-a").await.unwrap();

    assert!(kept.starts_with("test:"), "{kept}");
    assert!(secret_rows(&env.cloud.db).await.unwrap().is_empty());
    assert_eq!(told(&env, &["secret-is-set", "mail-a"]).await, "true");
}

#[tokio::test(flavor = "multi_thread")]
async fn more_than_is_signed_at_once_is_refused() {
    let env = Env::new().await;
    told(&env, &["public-key", "mail-a"]).await;
    let most = "a".repeat(64 * 1024);

    told(&env, &["sign", "mail-a", &most]).await;
    let line = step(&env, &["sign", "mail-a", &format!("{most}a")]).await;

    assert!(line.starts_with("err:invalid:"), "{line}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kept_value_copied_to_another_name_does_not_open() {
    let env = Env::new().await;
    told(&env, &["public-key", "mail-a"]).await;

    copy_key(&env.cloud.db, "mail-a", "mail-b").await.unwrap();
    let line = step(&env, &["sign", "mail-b", "a letter"]).await;

    assert_eq!(line, "err:unavailable:");
}

#[tokio::test(flavor = "multi_thread")]
async fn making_and_removing_a_key_each_leave_one_line_in_the_audit() {
    let env = Env::new().await;
    for _ in 0..2 {
        told(&env, &["public-key", "mail-a"]).await;
    }

    for _ in 0..2 {
        step(&env, &["secret-remove", "mail-a"]).await;
    }

    for action in ["component.key_create", "component.key_delete"] {
        let lines = audit_details(&env.cloud.db, action).await.unwrap();
        assert_eq!(lines.len(), 1, "{action} {lines:?}");
        assert!(lines[0].contains("mail-a"), "{lines:?}");
    }
}
