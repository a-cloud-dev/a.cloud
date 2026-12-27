use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::jwk::{Jwk, JwkSet};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde_json::{Map, Value};
use subtle::ConstantTimeEq;

pub const LEEWAY_SECONDS: u64 = 60;
const SIGNING_ALGORITHMS: [Algorithm; 9] = [
    Algorithm::RS256,
    Algorithm::RS384,
    Algorithm::RS512,
    Algorithm::PS256,
    Algorithm::PS384,
    Algorithm::PS512,
    Algorithm::ES256,
    Algorithm::ES384,
    Algorithm::EdDSA,
];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TokenError {
    #[error("the token is malformed")]
    Malformed,
    #[error("the token uses a signing algorithm that is not accepted")]
    Algorithm,
    #[error("no signing key matches the token")]
    UnknownKey(Option<String>),
    #[error("the signature is invalid")]
    Signature,
    #[error("the issuer does not match")]
    Issuer,
    #[error("the audience does not match")]
    Audience,
    #[error("the authorized party does not match")]
    AuthorizedParty,
    #[error("the token has expired")]
    Expired,
    #[error("the token is not valid yet")]
    NotYetValid,
    #[error("the nonce does not match")]
    Nonce,
    #[error("the token lacks the `{0}` claim")]
    Missing(&'static str),
}

pub struct Rules<'a> {
    pub issuer: &'a str,
    pub audience: &'a str,
    pub nonce: Option<&'a str>,
    pub required: &'a [&'static str],
    pub now: u64,
    pub leeway: u64,
}

pub fn verify(
    token: &str,
    keys: &JwkSet,
    rules: &Rules<'_>,
) -> Result<Map<String, Value>, TokenError> {
    let header = decode_header(token).map_err(|_| TokenError::Malformed)?;
    if !SIGNING_ALGORITHMS.contains(&header.alg) {
        return Err(TokenError::Algorithm);
    }
    let key = select(keys, header.kid.as_deref(), header.alg)?;
    let decoding =
        DecodingKey::from_jwk(key).map_err(|_| TokenError::UnknownKey(header.kid.clone()))?;

    let mut validation = Validation::new(header.alg);
    validation.algorithms = vec![header.alg];
    validation.leeway = rules.leeway;
    validation.validate_nbf = true;
    validation.validate_aud = true;
    validation.set_issuer(&[rules.issuer]);
    validation.set_audience(&[rules.audience]);
    let mut required: Vec<&str> = vec!["exp", "iss", "aud", "sub"];
    required.extend(rules.required.iter().copied());
    validation.set_required_spec_claims(&required);

    let data = decode::<Map<String, Value>>(token, &decoding, &validation).map_err(classify)?;
    let claims = data.claims;
    check_authorized_party(&claims, rules.audience)?;
    check_issued_at(&claims, rules.now, rules.leeway)?;
    check_nonce(&claims, rules.nonce)?;
    for name in rules.required {
        if !claims.contains_key(*name) {
            return Err(TokenError::Missing(name));
        }
    }
    Ok(claims)
}

pub fn select<'a>(
    keys: &'a JwkSet,
    kid: Option<&str>,
    alg: Algorithm,
) -> Result<&'a Jwk, TokenError> {
    let usable = |key: &&Jwk| {
        key.common
            .key_algorithm
            .is_none_or(|declared| declared.to_string() == algorithm_name(alg))
            && key
                .common
                .public_key_use
                .as_ref()
                .is_none_or(|usage| matches!(usage, jsonwebtoken::jwk::PublicKeyUse::Signature))
    };
    match kid {
        Some(kid) => keys
            .keys
            .iter()
            .filter(usable)
            .find(|key| key.common.key_id.as_deref() == Some(kid))
            .ok_or_else(|| TokenError::UnknownKey(Some(kid.to_owned()))),
        None => {
            let mut candidates = keys.keys.iter().filter(usable);
            match (candidates.next(), candidates.next()) {
                (Some(only), None) => Ok(only),
                _ => Err(TokenError::UnknownKey(None)),
            }
        }
    }
}

fn algorithm_name(alg: Algorithm) -> String {
    format!("{alg:?}")
}

fn classify(error: jsonwebtoken::errors::Error) -> TokenError {
    match error.kind() {
        ErrorKind::InvalidSignature => TokenError::Signature,
        ErrorKind::InvalidIssuer => TokenError::Issuer,
        ErrorKind::InvalidAudience => TokenError::Audience,
        ErrorKind::ExpiredSignature => TokenError::Expired,
        ErrorKind::ImmatureSignature => TokenError::NotYetValid,
        ErrorKind::InvalidAlgorithm | ErrorKind::InvalidAlgorithmName => TokenError::Algorithm,
        ErrorKind::MissingRequiredClaim(name) => TokenError::Missing(claim_name(name)),
        ErrorKind::InvalidKeyFormat | ErrorKind::InvalidRsaKey(_) | ErrorKind::InvalidEcdsaKey => {
            TokenError::Signature
        }
        _ => TokenError::Malformed,
    }
}

fn claim_name(name: &str) -> &'static str {
    match name {
        "exp" => "exp",
        "iss" => "iss",
        "aud" => "aud",
        "sub" => "sub",
        "nbf" => "nbf",
        _ => "claim",
    }
}

fn check_authorized_party(claims: &Map<String, Value>, client_id: &str) -> Result<(), TokenError> {
    let multiple = claims
        .get("aud")
        .and_then(Value::as_array)
        .is_some_and(|audiences| audiences.len() > 1);
    match claims.get("azp").and_then(Value::as_str) {
        Some(azp) if azp != client_id => Err(TokenError::AuthorizedParty),
        None if multiple => Err(TokenError::AuthorizedParty),
        _ => Ok(()),
    }
}

fn check_issued_at(claims: &Map<String, Value>, now: u64, leeway: u64) -> Result<(), TokenError> {
    let issued = claims.get("iat").and_then(Value::as_u64);
    if issued.is_some_and(|iat| iat > now + leeway) {
        return Err(TokenError::NotYetValid);
    }
    Ok(())
}

fn check_nonce(claims: &Map<String, Value>, expected: Option<&str>) -> Result<(), TokenError> {
    let Some(expected) = expected else {
        return Ok(());
    };
    let found = claims
        .get("nonce")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if found.is_empty() || !bool::from(found.as_bytes().ct_eq(expected.as_bytes())) {
        return Err(TokenError::Nonce);
    }
    Ok(())
}
