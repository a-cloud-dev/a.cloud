use axum::http::HeaderName;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use super::{ACCESS_KEY, REGION, SECRET_KEY};

pub(super) fn is_signed(head: &axum::http::request::Parts, body: &[u8]) -> bool {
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
    let mut amz: Vec<&str> = head.headers.keys().map(HeaderName::as_str).collect();
    amz.retain(|name| name.starts_with("x-amz-"));
    amz.sort_unstable();
    let headers: String = amz
        .iter()
        .map(|name| format!("{name}:{}\n", header(name)))
        .collect();
    let names = format!("host;{}", amz.join(";"));
    let canonical = format!(
        "{}\n{}\n{}\nhost:{}\n{headers}\n{names}\n{payload}",
        head.method,
        head.uri.path(),
        head.uri.query().unwrap_or_default(),
        header("host"),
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
