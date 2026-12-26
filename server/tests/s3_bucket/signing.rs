use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use super::{ACCESS_KEY, EMPTY, REGION, SECRET_KEY};

pub(super) fn is_signed(head: &axum::http::request::Parts, body: &[u8]) -> bool {
    let header = |name: &str| {
        head.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    };
    let (at, payload) = (header("x-amz-date"), header("x-amz-content-sha256"));
    if payload == EMPTY && !body.is_empty() {
        return false;
    }
    let canonical = format!(
        "{}\n{}\n{}\nhost:{}\nx-amz-content-sha256:{payload}\nx-amz-date:{at}\n\nhost;x-amz-content-sha256;x-amz-date\n{payload}",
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
            "AWS4-HMAC-SHA256 Credential={ACCESS_KEY}/{scope}, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature={signature}"
        )
}
