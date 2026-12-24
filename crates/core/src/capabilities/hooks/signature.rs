use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

const TOLERATED_SECONDS: i64 = 5 * 60;

pub(super) struct Signature<'a> {
    scheme: &'a str,
    prefix: &'a str,
    claim: &'a str,
}

impl<'a> Signature<'a> {
    pub(super) fn of(section: &'a Value) -> Self {
        Self {
            scheme: section["scheme"].as_str().unwrap_or_default(),
            prefix: section["prefix"].as_str().unwrap_or_default(),
            claim: section["claim"].as_str().unwrap_or("sha256"),
        }
    }
}

fn hashed(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn keyed(secret: &str, parts: &[&[u8]], sent: &[u8]) -> bool {
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    for part in parts {
        mac.update(part);
    }
    mac.verify_slice(sent).is_ok()
}

fn same(left: &str, right: &str) -> bool {
    let (left, right) = (Sha256::digest(left), Sha256::digest(right));
    left.iter()
        .zip(right.iter())
        .fold(0, |differs, (a, b)| differs | (a ^ b))
        == 0
}

fn over_body(secret: &str, sent: &str, body: &[u8]) -> Option<String> {
    let sent = hex::decode(sent).ok()?;
    keyed(secret, &[body], &sent).then(|| hashed(body))
}

fn timestamped(secret: &str, header: &str, body: &[u8], now: i64) -> Option<String> {
    let part = |name: &str| {
        header
            .split(',')
            .find_map(|part| part.trim().strip_prefix(name))
    };
    let at = part("t=")?;
    if now.abs_diff(at.parse().ok()?) > TOLERATED_SECONDS.unsigned_abs() {
        return None;
    }
    let sent = hex::decode(part("v1=")?).ok()?;
    let signed: [&[u8]; 3] = [at.as_bytes(), b".", body];
    keyed(secret, &signed, &sent).then(|| hashed(&signed.concat()))
}

fn token(secret: &str, sent: &str, claim: &str, body: &[u8], now: i64) -> Option<String> {
    let (signed, signature) = sent.rsplit_once('.')?;
    let (header, claims) = signed.split_once('.')?;
    let read = |part: &str| -> Option<Value> {
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).ok()?).ok()
    };
    if read(header)?["alg"] != "HS256" {
        return None;
    }
    let signature = URL_SAFE_NO_PAD.decode(signature).ok()?;
    if !keyed(secret, &[signed.as_bytes()], &signature) {
        return None;
    }
    let claims = read(claims)?;
    let is_expired = claims
        .get("exp")
        .is_some_and(|exp| exp.as_i64().is_none_or(|exp| exp <= now));
    let hash = hashed(body);
    (!is_expired && claims[claim].as_str() == Some(hash.as_str())).then_some(hash)
}

pub(super) fn verified(
    signature: &Signature<'_>,
    secret: &str,
    header: &str,
    body: &[u8],
    now: i64,
) -> Option<Option<String>> {
    let sent = header.strip_prefix(signature.prefix)?;
    match signature.scheme {
        "hmac-sha256" => over_body(secret, sent, body).map(Some),
        "timestamped-hmac-sha256" => timestamped(secret, sent, body, now).map(Some),
        "jwt-hs256" => token(secret, sent, signature.claim, body, now).map(Some),
        "token" => same(sent, secret).then_some(None),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const SECRET: &str = "test-only-secret";
    const BODY: &[u8] = br#"{"commits":1}"#;

    fn signed(bytes: &[u8]) -> String {
        let mut mac = HmacSha256::new_from_slice(SECRET.as_bytes()).ok();
        if let Some(mac) = mac.as_mut() {
            mac.update(bytes);
        }
        mac.map(|mac| hex::encode(mac.finalize().into_bytes()))
            .unwrap_or_default()
    }

    fn check(section: &Value, header: &str, now: i64) -> Option<Option<String>> {
        verified(&Signature::of(section), SECRET, header, BODY, now)
    }

    #[test]
    fn a_signature_over_the_body_needs_the_prefix_and_the_secret() {
        let section = json!({"scheme": "hmac-sha256", "prefix": "sha256="});

        let right = format!("sha256={}", signed(BODY));

        assert_eq!(check(&section, &right, 0), Some(Some(hashed(BODY))));
        for wrong in [signed(BODY), "sha256=00".to_owned(), String::new()] {
            assert_eq!(check(&section, &wrong, 0), None, "{wrong}");
        }
    }

    #[test]
    fn a_timestamped_signature_ages() {
        let section = json!({"scheme": "timestamped-hmac-sha256"});
        let content = [b"1000.".as_slice(), BODY].concat();
        let header = format!("t=1000,v1={}", signed(&content));

        assert!(check(&section, &header, 1300).is_some());
        assert_eq!(check(&section, &header, 1301), None);
        assert_eq!(
            check(&section, &header.replace("t=1000", "t=1001"), 1001),
            None
        );
    }

    #[test]
    fn a_time_far_from_now_is_refused_without_overflow() {
        let section = json!({"scheme": "timestamped-hmac-sha256"});
        for at in [i64::MIN, i64::MAX, -1] {
            let header = format!("t={at},v1=00");
            assert_eq!(check(&section, &header, i64::MAX), None, "{at}");
        }
    }

    #[test]
    fn a_token_of_the_secret_carries_the_hash_of_the_body() {
        let section = json!({"scheme": "jwt-hs256", "prefix": "Bearer "});
        let token = |header: Value, claims: Value| {
            let part = |value: Value| URL_SAFE_NO_PAD.encode(value.to_string());
            let content = format!("{}.{}", part(header), part(claims));
            let signature = hex::decode(signed(content.as_bytes())).unwrap_or_default();
            format!("Bearer {content}.{}", URL_SAFE_NO_PAD.encode(signature))
        };
        let right = json!({"alg": "HS256"});

        let good = token(right.clone(), json!({"sha256": hashed(BODY), "exp": 10}));
        let expired = token(right.clone(), json!({"sha256": hashed(BODY), "exp": 5}));
        let other = token(right, json!({"sha256": hashed(b"{}")}));
        let unsigned = token(json!({"alg": "none"}), json!({"sha256": hashed(BODY)}));

        assert!(check(&section, &good, 5).is_some());
        for wrong in [expired, other, unsigned] {
            assert_eq!(check(&section, &wrong, 5), None);
        }
    }

    #[test]
    fn an_expiry_that_is_not_a_whole_number_still_counts() {
        let section = json!({"scheme": "jwt-hs256", "prefix": "Bearer "});
        let part = |value: Value| URL_SAFE_NO_PAD.encode(value.to_string());
        for exp in [json!(4.5), json!("9"), json!("soon"), json!(null)] {
            let claims = json!({"sha256": hashed(BODY), "exp": exp});
            let content = format!("{}.{}", part(json!({"alg": "HS256"})), part(claims));
            let signature = hex::decode(signed(content.as_bytes())).unwrap_or_default();
            let sent = format!("Bearer {content}.{}", URL_SAFE_NO_PAD.encode(signature));

            assert_eq!(check(&section, &sent, 5), None, "{exp}");
        }
    }

    #[test]
    fn a_plain_token_is_the_secret_itself() {
        let section = json!({"scheme": "token"});

        assert_eq!(check(&section, SECRET, 0), Some(None));
        assert_eq!(check(&section, "guess", 0), None);
    }

    #[test]
    fn an_unknown_scheme_accepts_nothing() {
        assert_eq!(check(&json!({"scheme": "none"}), "", 0), None);
    }
}
