use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::identity::oidc::{Discovery, Oidc, OidcError, Rules, TokenError};
use app::identity::ssrf::NetworkPolicy;
use axum::Json;
use axum::routing::get;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use laravel::testing::prelude::*;
use p256::SecretKey;
use p256::elliptic_curve::Generate;
use p256::pkcs8::EncodePrivateKey;
use serde_json::{Value, json};

use crate::sso::keycloak::now;

const CLIENT: &str = "acloud";
const NONCE: &str = "nonce-value";

struct Signer {
    kid: String,
    der: Vec<u8>,
    jwk: Value,
}

impl Signer {
    fn new(kid: &str) -> Self {
        let secret = SecretKey::generate();
        let der = secret.to_pkcs8_der().expect("der").as_bytes().to_vec();
        let point = secret.public_key().to_sec1_bytes();
        let jwk = json!({
            "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": kid,
            "x": URL_SAFE_NO_PAD.encode(&point[1..33]),
            "y": URL_SAFE_NO_PAD.encode(&point[33..65]),
        });
        Self {
            kid: kid.to_owned(),
            der,
            jwk,
        }
    }

    fn sign(&self, claims: &Value) -> String {
        let mut header = Header::new(Algorithm::ES256);
        header.kid = Some(self.kid.clone());
        encode(&header, claims, &EncodingKey::from_ec_der(&self.der)).expect("token")
    }
}

fn claims() -> Value {
    json!({
        "iss": "https://idp.test", "aud": CLIENT, "sub": "user-1", "exp": now() + 300,
        "iat": now(), "nonce": NONCE, "email": "a@example.test",
    })
}

struct Idp {
    keys: Arc<Mutex<Vec<Value>>>,
    fetches: Arc<AtomicUsize>,
    port: u16,
}

impl Idp {
    async fn start(initial: Vec<Value>) -> Self {
        let keys = Arc::new(Mutex::new(initial));
        let fetches = Arc::new(AtomicUsize::new(0));
        let (served, counted) = (Arc::clone(&keys), Arc::clone(&fetches));
        let router = axum::Router::new().route(
            "/jwks",
            get(move || {
                let (served, counted) = (Arc::clone(&served), Arc::clone(&counted));
                async move {
                    counted.fetch_add(1, Ordering::SeqCst);
                    let keys = served.lock().expect("keys").clone();
                    Json(json!({ "keys": keys }))
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let port = listener.local_addr().expect("addr").port();
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        Self {
            keys,
            fetches,
            port,
        }
    }

    fn discovery(&self) -> Discovery {
        let jwks = format!("http://127.0.0.1:{}/jwks", self.port);
        serde_json::from_value(json!({
            "issuer": "https://idp.test", "authorization_endpoint": jwks,
            "token_endpoint": jwks, "jwks_uri": jwks,
        }))
        .expect("discovery")
    }
}

fn oidc(cooldown: Duration) -> Oidc {
    Oidc::with_key_cooldown(
        NetworkPolicy {
            allow_private: true,
        },
        cooldown,
    )
}

fn rules<'a>(audience: &'a str, nonce: Option<&'a str>) -> Rules<'a> {
    Rules {
        issuer: "https://idp.test",
        audience,
        nonce,
        required: &["iat"],
        now: now() + 2,
        leeway: 0,
    }
}

async fn check(oidc: &Oidc, idp: &Idp, token: &str, rules: &Rules<'_>) -> Result<(), TokenError> {
    match oidc.verify_with(&idp.discovery(), token, rules).await {
        Ok(_) => Ok(()),
        Err(OidcError::Untrusted(error)) => Err(error),
        Err(other) => unreachable!("{other}"),
    }
}

fn claim_cases(signer: &Signer) -> Vec<(&'static str, String, TokenError)> {
    let with = |change: &dyn Fn(&mut Value)| {
        let mut value = claims();
        change(&mut value);
        signer.sign(&value)
    };
    vec![
        (
            "wrong audience",
            with(&|c| c["aud"] = json!("other")),
            TokenError::Audience,
        ),
        (
            "two audiences",
            with(&|c| c["aud"] = json!([CLIENT, "other"])),
            TokenError::AuthorizedParty,
        ),
        (
            "wrong authorized party",
            with(&|c| c["azp"] = json!("other")),
            TokenError::AuthorizedParty,
        ),
        (
            "expired",
            with(&|c| c["exp"] = json!(now() - 10)),
            TokenError::Expired,
        ),
        (
            "wrong issuer",
            with(&|c| c["iss"] = json!("https://evil.test")),
            TokenError::Issuer,
        ),
        (
            "not yet valid",
            with(&|c| c["nbf"] = json!(now() + 3600)),
            TokenError::NotYetValid,
        ),
        (
            "issued in the future",
            with(&|c| c["iat"] = json!(now() + 3600)),
            TokenError::NotYetValid,
        ),
        (
            "no subject",
            with(&|c| drop(c.as_object_mut().and_then(|o| o.remove("sub")))),
            TokenError::Missing("sub"),
        ),
        (
            "another nonce",
            with(&|c| c["nonce"] = json!("replayed")),
            TokenError::Nonce,
        ),
        (
            "no nonce",
            with(&|c| drop(c.as_object_mut().and_then(|o| o.remove("nonce")))),
            TokenError::Nonce,
        ),
    ]
}

#[laravel::test(app = crate::sso::keycloak::app)]
async fn a_valid_token_passes(_app: Application) {
    let signer = Signer::new("k1");
    let idp = Idp::start(vec![signer.jwk.clone()]).await;

    let outcome = check(
        &oidc(Duration::ZERO),
        &idp,
        &signer.sign(&claims()),
        &rules(CLIENT, Some(NONCE)),
    )
    .await;

    assert_eq!(outcome, Ok(()));
}

#[laravel::test(app = crate::sso::keycloak::app)]
async fn every_claim_attack_is_refused(_app: Application) {
    let signer = Signer::new("k1");
    let idp = Idp::start(vec![signer.jwk.clone()]).await;
    let oidc = oidc(Duration::ZERO);

    for (name, token, expected) in claim_cases(&signer) {
        let outcome = check(&oidc, &idp, &token, &rules(CLIENT, Some(NONCE))).await;
        assert_eq!(outcome, Err(expected), "{name}");
    }
}

fn tamper_payload(good: &str) -> String {
    let parts: Vec<&str> = good.split('.').collect();
    let mut changed = claims();
    changed["sub"] = json!("admin");

    format!(
        "{}.{}.{}",
        parts[0],
        URL_SAFE_NO_PAD.encode(changed.to_string()),
        parts[2]
    )
}

fn unsigned(alg: &str) -> String {
    let header = URL_SAFE_NO_PAD.encode(format!(r#"{{"alg":"{alg}","typ":"JWT"}}"#));

    format!("{header}.{}.", URL_SAFE_NO_PAD.encode(claims().to_string()))
}

fn key_confusion(signer: &Signer) -> String {
    let mut header = Header::new(Algorithm::HS256);
    header.kid = Some("k1".to_owned());
    let public_x = signer.jwk["x"].as_str().expect("x");
    let key = EncodingKey::from_secret(public_x.as_bytes()).expect("key");

    encode(&header, &claims(), &key).expect("hs256")
}

#[laravel::test(app = crate::sso::keycloak::app)]
async fn forged_signatures_none_and_key_confusion_are_refused(_app: Application) {
    let signer = Signer::new("k1");
    let rogue = Signer::new("k1");
    let idp = Idp::start(vec![signer.jwk.clone()]).await;
    let oidc = oidc(Duration::ZERO);
    let good = signer.sign(&claims());
    let cut = &good[..good.len() - 4];
    let cases = [
        (
            "signed by another key",
            rogue.sign(&claims()),
            Some(TokenError::Signature),
        ),
        (
            "changed payload",
            tamper_payload(&good),
            Some(TokenError::Signature),
        ),
        ("truncated signature", cut.to_owned(), None),
        ("alg none", unsigned("none"), Some(TokenError::Malformed)),
        ("alg None", unsigned("None"), None),
        (
            "hmac with the public key",
            key_confusion(&signer),
            Some(TokenError::Algorithm),
        ),
        (
            "not a token",
            "not.a.jwt".to_owned(),
            Some(TokenError::Malformed),
        ),
        ("empty", String::new(), Some(TokenError::Malformed)),
    ];

    for (name, token, expected) in cases {
        let outcome = check(&oidc, &idp, &token, &rules(CLIENT, Some(NONCE))).await;
        match expected {
            Some(error) => assert_eq!(outcome, Err(error), "{name}"),
            None => assert!(outcome.is_err(), "{name}"),
        }
    }
}

#[laravel::test(app = crate::sso::keycloak::app)]
async fn signing_keys_rotate_without_a_restart_and_unknown_keys_cannot_hammer_the_endpoint(
    _app: Application,
) {
    let first = Signer::new("k1");
    let second = Signer::new("k2");
    let idp = Idp::start(vec![first.jwk.clone()]).await;
    let oidc = oidc(Duration::from_secs(300));
    let rules = rules(CLIENT, Some(NONCE));

    assert_eq!(
        check(&oidc, &idp, &first.sign(&claims()), &rules).await,
        Ok(())
    );
    assert_eq!(idp.fetches.load(Ordering::SeqCst), 1);
    idp.keys.lock().expect("keys").push(second.jwk.clone());
    let early = check(&oidc, &idp, &second.sign(&claims()), &rules).await;
    assert_eq!(early, Err(TokenError::UnknownKey(Some("k2".to_owned()))));
    for round in 0..5 {
        let unknown = Signer::new(&format!("never-{round}"));
        assert!(
            check(&oidc, &idp, &unknown.sign(&claims()), &rules)
                .await
                .is_err()
        );
    }
    assert_eq!(idp.fetches.load(Ordering::SeqCst), 1);

    let eager = self::oidc(Duration::ZERO);
    assert_eq!(
        check(&eager, &idp, &second.sign(&claims()), &rules).await,
        Ok(())
    );
    assert_eq!(
        check(&eager, &idp, &first.sign(&claims()), &rules).await,
        Ok(())
    );
}
