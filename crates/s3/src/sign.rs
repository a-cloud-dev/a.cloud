use std::path::Path;

use acloud_base::{Error, Result};
use hmac::{Hmac, Mac};
use jiff::Timestamp;
use reqwest::Method;
use sha2::{Digest, Sha256};
use url::{Position, Url};

use crate::S3Config;

pub(crate) fn stamp(at: Timestamp) -> String {
    at.strftime("%Y%m%dT%H%M%SZ").to_string()
}

pub(crate) fn digest(body: &[u8]) -> String {
    format!("{:x}", Sha256::digest(body))
}

pub(crate) async fn digest_of(file: &Path) -> Result<String> {
    let path = file.to_owned();
    let hashing = tokio::task::spawn_blocking(move || {
        let mut file = std::fs::File::open(path)?;
        let mut hasher = Sha256::new();
        std::io::copy(&mut file, &mut hasher)?;
        Ok(format!("{:x}", hasher.finalize()))
    });
    hashing.await.map_err(|_| Error::WorkerStopped)?
}

pub(crate) fn authorization(
    config: &S3Config,
    (method, url): (&Method, &Url),
    amz: &[(&str, &str)],
    payload: &str,
    at: &str,
) -> Result<String> {
    let mut names = "host".to_owned();
    let mut headers = String::new();
    for (name, value) in amz {
        names.push_str(&format!(";{name}"));
        headers.push_str(&format!("{name}:{value}\n"));
    }
    let request = format!(
        "{method}\n{}\n{}\nhost:{}\n{headers}\n{names}\n{payload}",
        url.path(),
        url.query().unwrap_or_default(),
        &url[Position::BeforeHost..Position::AfterPort],
    );
    let day = &at[..8];
    let scope = format!("{day}/{}/s3/aws4_request", config.region);
    let digest = digest(request.as_bytes());
    let to_sign = format!("AWS4-HMAC-SHA256\n{at}\n{scope}\n{digest}");
    let secret = format!("AWS4{}", config.secret_key).into_bytes();
    let signature = [day, &config.region, "s3", "aws4_request", &to_sign]
        .into_iter()
        .try_fold(secret, |key, step| hmac(&key, step.as_bytes()))?
        .iter()
        .fold(String::new(), |hex, byte| format!("{hex}{byte:02x}"));
    Ok(format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={names}, Signature={signature}",
        config.access_key
    ))
}

fn hmac(key: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key)
        .map_err(|error| Error::invalid("s3", error.to_string()))?;
    mac.update(data);
    Ok(mac.finalize().into_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_sha256_matches_rfc_vector() -> Result<()> {
        let mac = hmac(b"key", b"The quick brown fox jumps over the lazy dog")?;
        assert_eq!(
            hex::encode(mac),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
        Ok(())
    }

    #[test]
    fn a_stamp_matches_known_days() -> std::result::Result<(), jiff::Error> {
        assert_eq!(stamp(Timestamp::UNIX_EPOCH), "19700101T000000Z");
        let day = Timestamp::from_second(20_454 * 86_400 + 3_661)?;
        assert_eq!(stamp(day), "20260101T010101Z");
        Ok(())
    }
}
