mod leftovers;
mod multipart;
mod sign;
mod stall;

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use acloud_base::{Error, Result};
use acloud_files::blobs::{Backend, BlobStream, BoxFuture, RemoteBlobs};
use futures_util::{StreamExt, TryStreamExt};
use tokio::fs::File;
use tokio::sync::watch;
use tokio_util::io::ReaderStream;

use self::sign::{hex_lower, hmac_sha256, sha256_hex, utc_timestamps};
use laravel::http::client::reqwest::{self, Client, Method, StatusCode};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt, SeekFrom};

const PART_BYTES: usize = 64 * 1024;
const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";
const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const PATH_ENCODE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~')
    .remove(b'/');
const QUERY_ENCODE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct S3Config {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub prefix: String,
    pub access_key: String,
    pub secret_key: String,
    pub force_path_style: bool,
}

impl S3Config {
    pub fn object_key(&self, hash: &str) -> String {
        self.prefixed(&format!("blobs/{}/{}/{hash}", &hash[..2], &hash[2..4]))
    }

    fn prefixed(&self, key: &str) -> String {
        match self.prefix.trim_matches('/') {
            "" => key.to_owned(),
            prefix => format!("{prefix}/{key}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct S3Limits {
    pub connect: Duration,
    pub idle: Duration,
    pub part_bytes: u64,
}

impl Default for S3Limits {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            idle: Duration::from_secs(60),
            part_bytes: 64 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug)]
pub struct S3BlobStore {
    config: S3Config,
    client: Client,
    idle: Duration,
    part_bytes: u64,
    sent: Arc<AtomicU64>,
}

impl S3BlobStore {
    pub fn new(config: S3Config, limits: S3Limits) -> Result<Self> {
        let client = Client::builder()
            .connect_timeout(limits.connect)
            .user_agent("a.cloud-blobs")
            .build()
            .map_err(|error| Error::invalid("s3", error.to_string()))?;
        Ok(Self {
            config,
            client,
            idle: limits.idle,
            part_bytes: limits.part_bytes.max(1),
            sent: Arc::default(),
        })
    }

    pub fn sent_bytes(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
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
        (canonical_uri, query): (&str, &str),
        host: &str,
        payload_hash: &str,
    ) -> (String, String) {
        let (amz_date, date_stamp) = utc_timestamps(Duration::ZERO);
        let canonical_headers =
            format!("host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n");
        let signed_headers = "host;x-amz-content-sha256;x-amz-date";
        let canonical_request = format!(
            "{method}\n{canonical_uri}\n{query}\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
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

    async fn get(&self, hash: &str, range: Option<Range<u64>>) -> Result<reqwest::Response> {
        let key = self.config.object_key(hash);
        let mut request = self.request(Method::GET, (&key, &[]), EMPTY_SHA256)?;
        if let Some(range) = range {
            let last = range.end.saturating_sub(1);
            request = request.header("range", format!("bytes={}-{last}", range.start));
        }
        let response = stall::answer(request.send(), self.idle)
            .await
            .map_err(|reason| unreadable(&reason))?;
        if response.status() == StatusCode::NOT_FOUND {
            return Err(Error::NotFound);
        }
        let is_past_the_end = response.status() == StatusCode::RANGE_NOT_SATISFIABLE;
        if !response.status().is_success() && !is_past_the_end {
            return Err(unreadable(&format!("GET answered {}", response.status())));
        }
        Ok(response)
    }

    async fn upload(&self, hash: &str, file: &Path) -> Result<()> {
        let key = self.config.object_key(hash);
        let length = tokio::fs::metadata(file).await?.len();
        if length > self.part_bytes {
            return self.upload_in_parts(&key, file, length).await;
        }
        self.send((&key, &[]), file, (0, length)).await?;
        Ok(())
    }

    async fn send(
        &self,
        target: (&str, &[(&str, &str)]),
        file: &Path,
        (start, length): (u64, u64),
    ) -> Result<reqwest::Response> {
        let mut file = File::open(file).await?;
        file.seek(SeekFrom::Start(start)).await?;
        let (progress, moved) = watch::channel(());
        let sent = Arc::clone(&self.sent);
        let body =
            ReaderStream::with_capacity(file.take(length), PART_BYTES).inspect_ok(move |part| {
                sent.fetch_add(part.len() as u64, Ordering::Relaxed);
                progress.send_replace(());
            });
        let request = self
            .request(Method::PUT, target, UNSIGNED_PAYLOAD)?
            .header("content-type", "application/octet-stream")
            .header("content-length", length)
            .body(reqwest::Body::wrap_stream(body));
        let response = stall::upload(request.send(), moved, self.idle)
            .await
            .map_err(|reason| not_stored(&reason))?;
        if !response.status().is_success() {
            return Err(not_stored(&format!("PUT answered {}", response.status())));
        }
        Ok(response)
    }

    async fn remove(&self, hash: &str) -> Result<()> {
        let key = self.config.object_key(hash);
        let request = self.request(Method::DELETE, (&key, &[]), EMPTY_SHA256)?;
        let response = stall::answer(request.send(), self.idle)
            .await
            .map_err(|reason| not_stored(&reason))?;
        let status = response.status();
        if !status.is_success() && status != StatusCode::NOT_FOUND {
            return Err(not_stored(&format!("DELETE answered {status}")));
        }
        Ok(())
    }

    fn request(
        &self,
        method: Method,
        (key, query): (&str, &[(&str, &str)]),
        payload_hash: &str,
    ) -> Result<reqwest::RequestBuilder> {
        let (url, host, uri) = self.url_and_host(key)?;
        let query = query_string(query);
        let (amz_date, auth) =
            self.sign_headers(method.as_str(), (&uri, &query), &host, payload_hash);
        let url = if query.is_empty() {
            url
        } else {
            format!("{url}?{query}")
        };
        Ok(self
            .client
            .request(method, url)
            .header("x-amz-date", amz_date)
            .header("x-amz-content-sha256", payload_hash)
            .header("authorization", auth))
    }
}

impl RemoteBlobs for S3BlobStore {
    fn backend(&self) -> Backend {
        Backend::S3
    }

    fn put<'a>(&'a self, hash: &'a str, file: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.upload(hash, file))
    }

    fn read<'a>(&'a self, hash: &'a str, range: Range<u64>) -> BoxFuture<'a, Result<BlobStream>> {
        Box::pin(async move {
            let response = self.get(hash, Some(range)).await?;
            if response.status() == StatusCode::RANGE_NOT_SATISFIABLE {
                return Ok(Box::pin(futures_util::stream::empty()) as BlobStream);
            }
            Ok(stall::download(response, self.idle))
        })
    }

    fn fetch<'a>(&'a self, hash: &'a str, to: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let response = self.get(hash, None).await?;
            let mut stream = stall::download(response, self.idle);
            let mut file = File::create(to).await?;
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|error| unreadable(&error.to_string()))?;
                file.write_all(&chunk).await?;
            }
            file.flush().await?;
            Ok(())
        })
    }

    fn delete<'a>(&'a self, hash: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.remove(hash))
    }

    fn abort_leftovers(&self, older_than: Duration) -> BoxFuture<'_, Result<u64>> {
        Box::pin(self.sweep_parts(older_than))
    }
}

fn query_string(pairs: &[(&str, &str)]) -> String {
    let encode = |text: &str| utf8_percent_encode(text, QUERY_ENCODE).to_string();
    let mut encoded: Vec<String> = pairs
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect();
    encoded.sort_unstable();
    encoded.join("&")
}

fn not_stored(reason: &str) -> Error {
    tracing::error!(%reason, "the blob store did not take a change");
    Error::Storage { is_write: true }
}

fn unreadable(reason: &str) -> Error {
    tracing::error!(%reason, "the blob store did not give a blob");
    Error::Storage { is_write: false }
}
