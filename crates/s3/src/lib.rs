mod leftovers;
mod multipart;
mod sign;
mod stall;
#[cfg(feature = "testing")]
pub mod testing;

use std::fmt::{Debug, Formatter};
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use acloud_base::{Error, Result};
use acloud_files::blobs::{Backend, BlobStream, BoxFuture, Name, Parts, RemoteBlobs};
use futures_util::TryStreamExt;
use tokio::fs::File;
use tokio::sync::watch;
use tokio_util::io::ReaderStream;

use jiff::Timestamp;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::redirect::Policy;
use reqwest::{Body, Client, Method, RequestBuilder, Response, StatusCode};
use url::Url;

const BLOCK_BYTES: usize = 64 * 1024;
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

#[derive(Clone, PartialEq, Eq)]
pub struct S3Config {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub prefix: String,
    pub access_key: String,
    pub secret_key: String,
    pub force_path_style: bool,
}

impl Debug for S3Config {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("S3Config")
            .field("endpoint", &self.endpoint)
            .field("bucket", &self.bucket)
            .field("region", &self.region)
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

impl S3Config {
    pub fn object_key(&self, name: Name<'_>) -> String {
        self.prefixed(&match name {
            Name::Blob(hash) => format!("blobs/{}/{}/{hash}", &hash[..2], &hash[2..4]),
            Name::Piece(piece) => format!("pieces/{piece}"),
        })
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
    pub copy_part_bytes: u64,
}

impl Default for S3Limits {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            idle: Duration::from_secs(60),
            copy_part_bytes: 512 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug)]
pub struct S3BlobStore {
    config: S3Config,
    client: Client,
    idle: Duration,
    copy_part_bytes: u64,
    sent: Arc<AtomicU64>,
}

struct Sent {
    tag: String,
    bytes: u64,
}

impl S3BlobStore {
    pub fn new(config: S3Config, limits: S3Limits) -> Result<Self> {
        let client = Client::builder()
            .connect_timeout(limits.connect)
            .user_agent("a.cloud-blobs")
            .redirect(Policy::none())
            .build()
            .map_err(|error| Error::invalid("s3", error.to_string()))?;
        Ok(Self {
            config,
            client,
            idle: limits.idle,
            copy_part_bytes: limits.copy_part_bytes.max(1),
            sent: Arc::default(),
        })
    }

    pub fn sent_bytes(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
    }

    fn address(&self, key: &str, query: &[(&str, &str)]) -> Result<Url> {
        let wrong = || Error::invalid("s3", "S3_ENDPOINT must look like https://s3.example.com");
        let mut url = Url::parse(&self.config.endpoint).map_err(|_| wrong())?;
        let host = url.host_str().ok_or_else(wrong)?.to_owned();
        let bucket = &self.config.bucket;
        let mut path = url.path().trim_end_matches('/').to_owned();
        if self.config.force_path_style {
            path = format!("{path}/{bucket}");
        } else {
            url.set_host(Some(&format!("{bucket}.{host}")))
                .map_err(|_| wrong())?;
        }
        url.set_path(&format!("{path}/{}", utf8_percent_encode(key, PATH_ENCODE)));
        if !query.is_empty() {
            url.set_query(Some(&query_string(query)));
        }
        Ok(url)
    }

    fn request(&self, method: Method, target: (&str, &[(&str, &str)])) -> Result<RequestBuilder> {
        self.request_with(method, target, &[], EMPTY_SHA256)
    }

    fn request_with(
        &self,
        method: Method,
        (key, query): (&str, &[(&str, &str)]),
        amz: &[(&str, &str)],
        payload: &str,
    ) -> Result<RequestBuilder> {
        let url = self.address(key, query)?;
        let at = sign::stamp(Timestamp::now());
        let mut amz = amz.to_vec();
        amz.extend([("x-amz-content-sha256", payload), ("x-amz-date", &at)]);
        amz.sort_unstable();
        let signed = sign::authorization(&self.config, (&method, &url), &amz, payload, &at)?;
        let request = self.client.request(method, url);
        let request = amz.into_iter().fold(request, |request, (name, value)| {
            request.header(name, value)
        });
        Ok(request.header("authorization", signed))
    }

    async fn get(&self, name: Name<'_>, range: Option<Range<u64>>) -> Result<Response> {
        let key = self.config.object_key(name);
        let mut request = self.request(Method::GET, (&key, &[]))?;
        let expected = match range {
            Some(_) => StatusCode::PARTIAL_CONTENT,
            None => StatusCode::OK,
        };
        if let Some(range) = range {
            let last = range.end.saturating_sub(1);
            request = request.header("range", format!("bytes={}-{last}", range.start));
        }
        let response = stall::answer(request.send(), self.idle)
            .await
            .map_err(|reason| unreadable(&reason))?;
        match response.status() {
            StatusCode::NOT_FOUND => Err(Error::NotFound),
            status if status == expected || status == StatusCode::RANGE_NOT_SATISFIABLE => {
                Ok(response)
            }
            status => Err(unreadable(&format!("GET answered {status}"))),
        }
    }

    async fn require_size(&self, key: &str, expected: u64) -> Result<()> {
        let request = self.request(Method::HEAD, (key, &[]))?;
        let response = stall::answer(request.send(), self.idle)
            .await
            .map_err(|reason| not_stored(&reason))?;
        let length = response.headers().get("content-length");
        let stored = length.and_then(|length| length.to_str().ok()?.parse().ok());
        if response.status() == StatusCode::OK && stored == Some(expected) {
            return Ok(());
        }
        let status = response.status();
        Err(not_stored(&format!(
            "{expected} bytes were sent, HEAD answered {status} and {stored:?} bytes"
        )))
    }

    async fn send(&self, target: (&str, &[(&str, &str)]), file: &Path) -> Result<Sent> {
        let payload = sign::digest_of(file).await?;
        let file = File::open(file).await?;
        let length = file.metadata().await?.len();
        let (progress, moved) = watch::channel(());
        let sent = Arc::clone(&self.sent);
        let body = ReaderStream::with_capacity(file, BLOCK_BYTES).inspect_ok(move |part| {
            sent.fetch_add(part.len() as u64, Ordering::Relaxed);
            progress.send_replace(());
        });
        let request = self
            .request_with(Method::PUT, target, &[], &payload)?
            .header("content-type", "application/octet-stream")
            .header("content-length", length)
            .body(Body::wrap_stream(body));
        let response = stall::upload(request.send(), moved, self.idle)
            .await
            .map_err(|reason| not_stored(&reason))?;
        if !response.status().is_success() {
            return Err(not_stored(&format!("PUT answered {}", response.status())));
        }
        response
            .headers()
            .get("etag")
            .and_then(|value| value.to_str().ok())
            .map(|tag| Sent {
                tag: tag.to_owned(),
                bytes: length,
            })
            .ok_or_else(|| not_stored("PUT was answered without a tag"))
    }

    async fn remove(&self, target: (&str, &[(&str, &str)])) -> Result<()> {
        let request = self.request(Method::DELETE, target)?;
        let response = stall::answer(request.send(), self.idle)
            .await
            .map_err(|reason| not_stored(&reason))?;
        match response.status() {
            StatusCode::NOT_FOUND => Ok(()),
            status if status.is_success() => Ok(()),
            status => Err(not_stored(&format!("DELETE answered {status}"))),
        }
    }
}

impl RemoteBlobs for S3BlobStore {
    fn backend(&self) -> Backend {
        Backend::S3
    }

    fn put<'a>(&'a self, name: Name<'a>, file: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let key = self.config.object_key(name);
            self.send((&key, &[]), file).await?;
            Ok(())
        })
    }

    fn begin<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<Box<dyn Parts>>> {
        Box::pin(async move { Ok(Box::new(self.begin_parts(name).await?) as Box<dyn Parts>) })
    }

    fn copy<'a>(&'a self, from: Name<'a>, to: Name<'a>, size: u64) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.copy_in_parts(from, to, size))
    }

    fn read<'a>(&'a self, name: Name<'a>, range: Range<u64>) -> BoxFuture<'a, Result<BlobStream>> {
        Box::pin(async move {
            let response = self.get(name, Some(range)).await?;
            if response.status() == StatusCode::RANGE_NOT_SATISFIABLE {
                return Ok(Box::pin(futures_util::stream::empty()) as BlobStream);
            }
            Ok(stall::download(response, self.idle))
        })
    }

    fn fetch<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<(u64, BlobStream)>> {
        Box::pin(async move {
            let response = self.get(name, None).await?;
            let size = response
                .content_length()
                .ok_or_else(|| unreadable("GET was answered without a length"))?;
            Ok((size, stall::download(response, self.idle)))
        })
    }

    fn delete<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { self.remove((&self.config.object_key(name), &[])).await })
    }

    fn abandon<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let key = self.config.object_key(name);
            if let Err(error) = self.abort_all_of(&key).await {
                tracing::warn!(%error, "unfinished parts of a piece stay in the store");
            }
            self.delete(name).await
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bucket_is_part_of_the_path_or_of_the_host() -> Result<()> {
        for (force_path_style, expected) in [
            (
                true,
                "http://store.test:9000/base/photos/a%20b?uploadId=1%2F2",
            ),
            (
                false,
                "http://photos.store.test:9000/base/a%20b?uploadId=1%2F2",
            ),
        ] {
            let config = S3Config {
                endpoint: "http://store.test:9000/base/".to_owned(),
                bucket: "photos".to_owned(),
                region: String::new(),
                prefix: String::new(),
                access_key: String::new(),
                secret_key: String::new(),
                force_path_style,
            };
            let store = S3BlobStore::new(config, S3Limits::default())?;
            let url = store.address("a b", &[("uploadId", "1/2")])?;
            assert_eq!(url.as_str(), expected);
        }
        Ok(())
    }
}
