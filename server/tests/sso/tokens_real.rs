use std::sync::Arc;
use std::time::Duration;

use acloud_outbound::Policy;
use app::identity::oidc::{Discovery, Oidc, OidcError, Rules, TokenError};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::sso::keycloak::{ISSUER, now};

async fn keycloak_id_token(client: &str, secret: &str, user: &str) -> String {
    let answer: Value = reqwest::Client::new()
        .post(format!("{ISSUER}/protocol/openid-connect/token"))
        .form(&[
            ("grant_type", "password"),
            ("client_id", client),
            ("client_secret", secret),
            ("username", user),
            ("password", &format!("{user}-Pass-12345")),
            ("scope", "openid profile email"),
        ])
        .send()
        .await
        .expect("token request")
        .json()
        .await
        .expect("json");
    answer["id_token"].as_str().expect("an id token").to_owned()
}

async fn keycloak_discovery(oidc: &Oidc) -> Arc<Discovery> {
    oidc.discover_issuer(ISSUER).await.expect("discovery")
}

fn real_rules<'a>(audience: &'a str, leeway: u64) -> Rules<'a> {
    Rules {
        issuer: ISSUER,
        audience,
        nonce: None,
        required: &["iat"],
        now: now(),
        leeway,
    }
}

async fn verify_real(
    oidc: &Oidc,
    discovery: &Discovery,
    token: &str,
    rules: &Rules<'_>,
) -> Result<serde_json::Map<String, Value>, TokenError> {
    match oidc.verify_with(discovery, token, rules).await {
        Ok(claims) => Ok(claims),
        Err(OidcError::Untrusted(error)) => Err(error),
        Err(other) => unreachable!("{other}"),
    }
}

fn payload_with_other_subject(token: &str) -> String {
    let parts: Vec<&str> = token.split('.').collect();
    let mut payload: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).expect("payload")).expect("json");
    payload["sub"] = json!("00000000-0000-0000-0000-000000000000");

    format!(
        "{}.{}.{}",
        parts[0],
        URL_SAFE_NO_PAD.encode(payload.to_string()),
        parts[2]
    )
}

#[laravel::test(app = crate::sso::keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn a_genuine_keycloak_token_validates_against_the_published_key_set(_app: Application) {
    let oidc = Oidc::new(Policy::chosen_by_an_administrator()).expect("a client");
    let discovery = keycloak_discovery(&oidc).await;
    let genuine = keycloak_id_token("acloud", "acloud-secret", "alice").await;

    let claims = verify_real(&oidc, &discovery, &genuine, &real_rules("acloud", 60))
        .await
        .expect("genuine token");

    assert_eq!(claims["preferred_username"], "alice");
    assert_eq!(claims["groups"].as_array().map(Vec::len), Some(2));
}

#[laravel::test(app = crate::sso::keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn real_keycloak_tokens_fail_when_audience_issuer_payload_or_algorithm_are_wrong(
    _app: Application,
) {
    let oidc = Oidc::new(Policy::chosen_by_an_administrator()).expect("a client");
    let discovery = keycloak_discovery(&oidc).await;
    let genuine = keycloak_id_token("acloud", "acloud-secret", "alice").await;
    let other_client = keycloak_id_token("other", "other-secret", "alice").await;
    let none = format!(
        "{}.{}.",
        URL_SAFE_NO_PAD.encode(r#"{"alg":"none"}"#),
        genuine.split('.').nth(1).unwrap_or_default()
    );
    let other_issuer = Rules {
        issuer: "http://localhost:18180/realms/other",
        ..real_rules("acloud", 60)
    };
    let cases = [
        (
            "issued to another client",
            other_client,
            real_rules("acloud", 60),
            TokenError::Audience,
        ),
        (
            "changed payload",
            payload_with_other_subject(&genuine),
            real_rules("acloud", 60),
            TokenError::Signature,
        ),
        (
            "alg none",
            none,
            real_rules("acloud", 60),
            TokenError::Malformed,
        ),
        ("another issuer", genuine, other_issuer, TokenError::Issuer),
    ];

    for (name, token, rules, expected) in cases {
        let outcome = verify_real(&oidc, &discovery, &token, &rules).await;
        assert_eq!(outcome.err(), Some(expected), "{name}");
    }
}

#[laravel::test(app = crate::sso::keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn a_real_keycloak_token_is_refused_after_it_expires(_app: Application) {
    let oidc = Oidc::new(Policy::chosen_by_an_administrator()).expect("a client");
    let discovery = keycloak_discovery(&oidc).await;
    let token = keycloak_id_token("short", "short-secret", "alice").await;
    assert!(
        oidc.verify_with(&discovery, &token, &real_rules("short", 0))
            .await
            .is_ok()
    );

    tokio::time::sleep(Duration::from_secs(5)).await;

    let late = oidc
        .verify_with(&discovery, &token, &real_rules("short", 0))
        .await;
    assert!(
        matches!(late, Err(OidcError::Untrusted(TokenError::Expired))),
        "{late:?}"
    );
}
