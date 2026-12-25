use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use acloud_base::{Error, Result};
use acloud_core::transfers::TransferGuard;
use acloud_core::{BlobStream, RemoteBlobStore, S3Config};
use futures_util::TryStreamExt;
use laravel::http::client::reqwest::{self, Client, Method, StatusCode};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

const TIMEOUT: Duration = Duration::from_secs(120);
const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";
const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const PATH_ENCODE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~')
    .remove(b'/');

#[derive(Debug)]
pub struct S3BlobStore {
    config: S3Config,
    client: Client,
}

impl S3BlobStore {
    pub fn new(config: S3Config) -> Result<Self> {
        let client = Client::builder()
            .timeout(TIMEOUT)
            .user_agent("a.cloud-blobs")
            .build()
            .map_err(|error| Error::invalid("s3", error.to_string()))?;
        Ok(Self { config, client })
    }

    fn url_and_host(&self, key: &str) -> Result<(String, String, String)> {
        let endpoint = self.config.endpoint.trim_end_matches('/');
        let encoded_key = utf8_percent_encode(key, PATH_ENCODE).to_string();
        let (url, canonical_uri) = if self.config.force_path_style {
            let uri = format!("/{}/{}", self.config.bucket, encoded_key);
            (format!("{endpoint}{uri}"), uri)
        } else {
            let uri = format!("/{encoded_key}");
            let (scheme, rest) = endpoint.split_once("://").ok_or_else(|| {
                Error::invalid("s3", "S3_ENDPOINT must include http:// or https://")
            })?;
            (
                format!("{scheme}://{}.{rest}{uri}", self.config.bucket),
                uri,
            )
        };
        let parsed =
            url::Url::parse(&url).map_err(|error| Error::invalid("s3", error.to_string()))?;
        let host = match parsed.port() {
            Some(port) => format!("{}:{port}", parsed.host_str().unwrap_or_default()),
            None => parsed.host_str().unwrap_or_default().to_owned(),
        };
        Ok((url, host, canonical_uri))
    }

    fn sign_headers(
        &self,
        method: &str,
        canonical_uri: &str,
        host: &str,
        payload_hash: &str,
    ) -> (String, String) {
        let (amz_date, date_stamp) = utc_timestamps();
        let canonical_headers =
            format!("host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n");
        let signed_headers = "host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "{method}\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let scope = format!("{date_stamp}/{}/s3/aws4_request", self.config.region);
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
            sha256_hex(canonical_request.as_bytes())
        );
        let k_date = hmac_sha256(
            format!("AWS4{}", self.config.secret_key).as_bytes(),
            date_stamp.as_bytes(),
        );
        let k_region = hmac_sha256(&k_date, self.config.region.as_bytes());
        let k_service = hmac_sha256(&k_region, b"s3");
        let k_signing = hmac_sha256(&k_service, b"aws4_request");
        let signature = hex_lower(&hmac_sha256(&k_signing, string_to_sign.as_bytes()));
        let auth = format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
            self.config.access_key
        );
        (amz_date, auth)
    }

    fn request(
        &self,
        method: Method,
        key: &str,
        payload_hash: &str,
    ) -> Result<reqwest::RequestBuilder> {
        let (url, host, uri) = self.url_and_host(key)?;
        let (amz_date, auth) = self.sign_headers(method.as_str(), &uri, &host, payload_hash);
        Ok(self
            .client
            .request(method, url)
            .header("x-amz-date", amz_date)
            .header("x-amz-content-sha256", payload_hash)
            .header("authorization", auth))
    }
}

impl RemoteBlobStore for S3BlobStore {
    fn backend_name(&self) -> &'static str {
        "s3"
    }

    fn put<'a>(
        &'a self,
        hash: &'a str,
        file: PathBuf,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            let key = self.config.object_key(hash);
            let bytes = tokio::fs::read(&file).await?;
            let response = self
                .request(Method::PUT, &key, UNSIGNED_PAYLOAD)?
                .header("content-type", "application/octet-stream")
                .body(bytes)
                .send()
                .await
                .map_err(io_error)?;
            if !response.status().is_success() {
                return Err(Error::invalid(
                    "s3",
                    format!("S3 PUT failed with status {}", response.status()),
                ));
            }
            Ok(())
        })
    }

    fn get_range<'a>(
        &'a self,
        hash: &'a str,
        start: u64,
        length: u64,
        transfer: Option<TransferGuard>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<BlobStream>> + Send + 'a>> {
        Box::pin(async move {
            let key = self.config.object_key(hash);
            let mut builder = self.request(Method::GET, &key, EMPTY_SHA256)?;
            if length > 0 {
                let end = start.saturating_add(length.saturating_sub(1));
                builder = builder.header("range", format!("bytes={start}-{end}"));
            }
            let response = builder.send().await.map_err(io_error)?;
            if response.status() == StatusCode::NOT_FOUND {
                return Err(Error::NotFound);
            }
            if !response.status().is_success() {
                return Err(Error::invalid(
                    "s3",
                    format!("S3 GET failed with status {}", response.status()),
                ));
            }
            let guard = transfer;
            let stream = response.bytes_stream().map_err(io::Error::other);
            use futures_util::StreamExt;
            let guarded = futures_util::stream::unfold(
                (Box::pin(stream), guard),
                |(mut inner, hold)| async move {
                    let item = inner.next().await?;
                    Some((item, (inner, hold)))
                },
            )
            .fuse();
            Ok(Box::pin(guarded) as BlobStream)
        })
    }

    fn download_to_file<'a>(
        &'a self,
        hash: &'a str,
        dest: PathBuf,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            let key = self.config.object_key(hash);
            let response = self
                .request(Method::GET, &key, EMPTY_SHA256)?
                .send()
                .await
                .map_err(io_error)?;
            if response.status() == StatusCode::NOT_FOUND {
                return Err(Error::NotFound);
            }
            if !response.status().is_success() {
                return Err(Error::invalid(
                    "s3",
                    format!("S3 GET failed with status {}", response.status()),
                ));
            }
            let mut file = tokio::fs::File::create(&dest).await?;
            let mut stream = response.bytes_stream();
            use futures_util::StreamExt;
            while let Some(chunk) = stream.next().await {
                let data = chunk.map_err(io_error)?;
                file.write_all(&data).await?;
            }
            file.flush().await?;
            Ok(())
        })
    }

    fn delete<'a>(
        &'a self,
        hash: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            let key = self.config.object_key(hash);
            let response = self
                .request(Method::DELETE, &key, EMPTY_SHA256)?
                .send()
                .await
                .map_err(io_error)?;
            if response.status() == StatusCode::NOT_FOUND || response.status().is_success() {
                return Ok(());
            }
            Err(Error::invalid(
                "s3",
                format!("S3 DELETE failed with status {}", response.status()),
            ))
        })
    }
}

fn io_error(error: reqwest::Error) -> Error {
    Error::Io(io::Error::other(error.to_string()))
}

fn sha256_hex(data: &[u8]) -> String {
    hex_lower(&Sha256::digest(data))
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut padded = [0_u8; 64];
    if key.len() > 64 {
        let hashed = Sha256::digest(key);
        padded[..32].copy_from_slice(&hashed);
    } else {
        padded[..key.len()].copy_from_slice(key);
    }
    let mut inner = [0x36_u8; 64];
    let mut outer = [0x5c_u8; 64];
    for i in 0..64 {
        inner[i] ^= padded[i];
        outer[i] ^= padded[i];
    }
    let mut hasher = Sha256::new();
    hasher.update(inner);
    hasher.update(data);
    let inner_digest = hasher.finalize();
    let mut outer_hasher = Sha256::new();
    outer_hasher.update(outer);
    outer_hasher.update(inner_digest);
    let result = outer_hasher.finalize();
    let mut out = [0_u8; 32];
    out.copy_from_slice(&result);
    out
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn utc_timestamps() -> (String, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(i64::try_from(days).unwrap_or(0));
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    let date = format!("{year:04}{month:02}{day:02}");
    let full = format!("{date}T{hour:02}{minute:02}{second:02}Z");
    (full, date)
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = u64::try_from(z - era * 146_097).unwrap_or(0);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = i64::try_from(yoe).unwrap_or(0) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (
        year,
        u32::try_from(m).unwrap_or(1),
        u32::try_from(d).unwrap_or(1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_sha256_matches_rfc_vector() {
        let mac = hmac_sha256(b"key", b"The quick brown fox jumps over the lazy dog");
        assert_eq!(
            hex_lower(&mac),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
    }

    #[test]
    fn civil_date_matches_known_epoch() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_454), (2026, 1, 1));
    }
}
