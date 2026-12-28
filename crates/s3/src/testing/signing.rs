use axum::http::request::Parts;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use super::{ACCESS_KEY, REGION, SECRET_KEY};

pub(super) fn is_signed(head: &Parts, body: &[u8]) -> bool {
    let header = |name: &str| {
        head.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    };
    let (at, payload) = (header("x-amz-date"), header("x-amz-content-sha256"));
    if payload != hex::encode(Sha256::digest(body)) {
        return false;
    }
    let names = header("authorization")
        .split_once("SignedHeaders=")
        .and_then(|(_, rest)| rest.split_once(','))
        .map(|(names, _)| names)
        .unwrap_or_default();
    let mut signed_names = names.split(';');
    if !["host", "x-amz-content-sha256", "x-amz-date"]
        .iter()
        .all(|needed| signed_names.clone().any(|name| name == *needed))
    {
        return false;
    }
    let headers = signed_names.try_fold(String::new(), |all, name| {
        let value = head.headers.get(name)?.to_str().ok()?;
        Some(format!("{all}{name}:{value}\n"))
    });
    let Some(headers) = headers else {
        return false;
    };
    let canonical = format!(
        "{}\n{}\n{}\n{headers}\n{names}\n{payload}",
        head.method,
        head.uri.path(),
        canonical_query(head.uri.query().unwrap_or_default()),
    );
    let day = at.get(..8).unwrap_or_default();
    let scope = format!("{day}/{REGION}/s3/aws4_request");
    let digest = hex::encode(Sha256::digest(canonical));
    let signed = format!("AWS4-HMAC-SHA256\n{at}\n{scope}\n{digest}");
    let signature = [day, REGION, "s3", "aws4_request", &signed]
        .into_iter()
        .try_fold(format!("AWS4{SECRET_KEY}").into_bytes(), |key, step| {
            let mut mac = Hmac::<Sha256>::new_from_slice(&key).ok()?;
            mac.update(step.as_bytes());
            Some(mac.finalize().into_bytes().to_vec())
        })
        .map(hex::encode)
        .unwrap_or_default();
    header("authorization")
        == format!(
            "AWS4-HMAC-SHA256 Credential={ACCESS_KEY}/{scope}, SignedHeaders={names}, Signature={signature}"
        )
}

pub(super) fn has_checksum(head: &Parts) -> bool {
    head.headers.keys().any(|name| {
        let name = name.as_str();
        name.starts_with("x-amz-checksum-")
            || name == "x-amz-sdk-checksum-algorithm"
            || name == "x-amz-trailer"
    })
}

fn canonical_query(query: &str) -> String {
    let mut pairs: Vec<String> = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.contains('=') {
            true => pair.to_owned(),
            false => format!("{pair}="),
        })
        .collect();
    pairs.sort_unstable();
    pairs.join("&")
}
