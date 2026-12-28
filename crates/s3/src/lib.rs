mod asking;
mod leftovers;
mod multipart;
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
use aws_sdk_s3::Client;
use aws_sdk_s3::config::retry::RetryConfig;
use aws_sdk_s3::config::timeout::TimeoutConfig;
use aws_sdk_s3::config::{
    BehaviorVersion, Config, Credentials, Region, RequestChecksumCalculation,
    ResponseChecksumValidation, StalledStreamProtectionConfig,
};
use aws_sdk_s3::error::{DisplayErrorContext, ProvideErrorMetadata};
use aws_sdk_s3::operation::get_object::GetObjectOutput;
use aws_sdk_s3::primitives::ByteStream;
use aws_smithy_http_client::tls::{Provider, rustls_provider::CryptoMode};
use sha2::{Digest, Sha256};
use url::Url;

use asking::{Answer, Progress, Refusal, Sent};

const BLOCK_BYTES: usize = 64 * 1024;
const ATTEMPTS: u32 = 3;
const RANGE_NOT_SATISFIABLE: u16 = 416;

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

impl S3BlobStore {
    pub fn new(config: S3Config, limits: S3Limits) -> Result<Self> {
        let is_address = Url::parse(&config.endpoint)
            .is_ok_and(|url| url.has_host() && matches!(url.scheme(), "http" | "https"));
        if !is_address {
            let reason = "S3_ENDPOINT must look like https://s3.example.com";
            return Err(Error::invalid("s3", reason));
        }
        Ok(Self {
            client: client(&config, limits.connect),
            config,
            idle: limits.idle,
            copy_part_bytes: limits.copy_part_bytes.max(1),
            sent: Arc::default(),
        })
    }

    pub fn sent_bytes(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
    }

    async fn ask<T, E, F>(&self, send: impl FnOnce(Progress) -> F) -> Answer<T>
    where
        F: Future<Output = Sent<T, E>>,
        E: ProvideErrorMetadata + std::error::Error + 'static,
    {
        asking::ask(send, &self.sent, self.idle).await
    }

    async fn get(&self, name: Name<'_>, range: Option<String>) -> Result<Option<GetObjectOutput>> {
        let get = self
            .client
            .get_object()
            .bucket(&self.config.bucket)
            .key(self.config.object_key(name))
            .set_range(range);
        let answered = tokio::time::timeout(self.idle, get.send())
            .await
            .map_err(|_| unreadable("the store stayed silent"))?;
        answered.map(Some).or_else(|error| {
            let refusal = Refusal::from(error);
            match (refusal.code.as_deref(), refusal.status) {
                (Some("NoSuchKey"), _) => Err(Error::NotFound),
                (_, Some(RANGE_NOT_SATISFIABLE)) => Ok(None),
                _ => Err(unreadable(&refusal.reason)),
            }
        })
    }

    async fn require_size(&self, key: &str, expected: u64) -> Result<()> {
        let head = self
            .client
            .head_object()
            .bucket(&self.config.bucket)
            .key(key);
        let found = self
            .ask(|progress| head.customize().interceptor(progress).send())
            .await?;
        let stored = found.content_length.map(u64::try_from);
        if stored == Some(Ok(expected)) {
            return Ok(());
        }
        Err(not_stored(&format!(
            "{expected} bytes were sent, {:?} are stored",
            found.content_length
        )))
    }

    async fn body_of(&self, file: &Path) -> Result<(ByteStream, String, u64)> {
        let payload = digest_of(file).await?;
        let bytes = tokio::fs::metadata(file).await?.len();
        let body = ByteStream::read_from()
            .path(file)
            .buffer_size(BLOCK_BYTES)
            .build()
            .await
            .map_err(|error| not_stored(&DisplayErrorContext(&error).to_string()))?;
        Ok((body, payload, bytes))
    }

    async fn put_whole(&self, name: Name<'_>, file: &Path) -> Result<()> {
        let (body, payload, _) = self.body_of(file).await?;
        let put = self
            .client
            .put_object()
            .bucket(&self.config.bucket)
            .key(self.config.object_key(name))
            .content_type("application/octet-stream")
            .body(body);
        let taken = self
            .ask(|progress| {
                let progress = progress.signing(payload);
                put.customize().interceptor(progress).send()
            })
            .await?;
        match taken.e_tag {
            Some(_) => Ok(()),
            None => Err(not_stored("a blob was answered without a tag")),
        }
    }

    async fn remove<T, E, F>(&self, send: impl FnOnce(Progress) -> F) -> Result<()>
    where
        F: Future<Output = Sent<T, E>>,
        E: ProvideErrorMetadata + std::error::Error + 'static,
    {
        match self.ask(send).await {
            Ok(_) => Ok(()),
            Err(refusal) if refusal.is_missing_object() => Ok(()),
            Err(refusal) => Err(refusal.into()),
        }
    }
}

impl RemoteBlobs for S3BlobStore {
    fn backend(&self) -> Backend {
        Backend::S3
    }

    fn put<'a>(&'a self, name: Name<'a>, file: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.put_whole(name, file))
    }

    fn begin<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<Box<dyn Parts>>> {
        Box::pin(async move { Ok(Box::new(self.begin_parts(name).await?) as Box<dyn Parts>) })
    }

    fn copy<'a>(&'a self, from: Name<'a>, to: Name<'a>, size: u64) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.copy_in_parts(from, to, size))
    }

    fn read<'a>(&'a self, name: Name<'a>, range: Range<u64>) -> BoxFuture<'a, Result<BlobStream>> {
        Box::pin(async move {
            let (first, last) = (range.start, range.end.saturating_sub(1));
            let Some(object) = self
                .get(name, Some(format!("bytes={first}-{last}")))
                .await?
            else {
                return Ok(Box::pin(futures_util::stream::empty()) as BlobStream);
            };
            let given = object.content_range.as_deref().unwrap_or_default();
            if !given.starts_with(&format!("bytes {first}-")) {
                return Err(unreadable("GET was answered with another range"));
            }
            Ok(asking::download(object.body, self.idle))
        })
    }

    fn fetch<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<(u64, BlobStream)>> {
        Box::pin(async move {
            let object = self.get(name, None).await?;
            let sized = object.and_then(|object| {
                let size = u64::try_from(object.content_length?).ok()?;
                Some((size, object.body))
            });
            let (size, body) =
                sized.ok_or_else(|| unreadable("GET was answered without a length"))?;
            Ok((size, asking::download(body, self.idle)))
        })
    }

    fn delete<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let delete = self
                .client
                .delete_object()
                .bucket(&self.config.bucket)
                .key(self.config.object_key(name));
            self.remove(|progress| delete.customize().interceptor(progress).send())
                .await
        })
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

fn client(config: &S3Config, connect: Duration) -> Client {
    let http = aws_smithy_http_client::Builder::new()
        .tls_provider(Provider::Rustls(CryptoMode::AwsLc))
        .build_https();
    let credentials = Credentials::new(
        &config.access_key,
        &config.secret_key,
        None,
        None,
        "a.cloud settings",
    );
    let settings = Config::builder()
        .behavior_version(BehaviorVersion::latest())
        .http_client(http)
        .endpoint_url(&config.endpoint)
        .region(Region::new(config.region.clone()))
        .credentials_provider(credentials)
        .force_path_style(config.force_path_style)
        .request_checksum_calculation(RequestChecksumCalculation::WhenRequired)
        .response_checksum_validation(ResponseChecksumValidation::WhenRequired)
        .retry_config(RetryConfig::standard().with_max_attempts(ATTEMPTS))
        .timeout_config(TimeoutConfig::builder().connect_timeout(connect).build())
        .stalled_stream_protection(StalledStreamProtectionConfig::disabled());
    Client::from_conf(settings.build())
}

async fn digest_of(file: &Path) -> Result<String> {
    let path = file.to_owned();
    let hashing = tokio::task::spawn_blocking(move || {
        let mut file = std::fs::File::open(path)?;
        let mut hasher = Sha256::new();
        std::io::copy(&mut file, &mut hasher)?;
        Ok(format!("{:x}", hasher.finalize()))
    });
    hashing.await.map_err(|_| Error::WorkerStopped)?
}

impl From<Refusal> for Error {
    fn from(refusal: Refusal) -> Self {
        not_stored(&refusal.reason)
    }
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
    use aws_sdk_s3::presigning::PresigningConfig;

    use super::*;

    #[test]
    fn an_endpoint_that_is_no_address_is_refused_at_the_start() {
        for endpoint in ["", "store.test:9000", "ftp://store.test"] {
            let config = testing::config(endpoint.to_owned());
            assert!(S3BlobStore::new(config, S3Limits::default()).is_err());
        }
    }

    #[tokio::test]
    async fn a_bucket_is_part_of_the_path_or_of_the_host() -> anyhow::Result<()> {
        for (force_path_style, expected) in [
            (true, "http://store.test:9000/base/photos/a%20b?"),
            (false, "http://photos.store.test:9000/base/a%20b?"),
        ] {
            let config = S3Config {
                endpoint: "http://store.test:9000/base/".to_owned(),
                bucket: "photos".to_owned(),
                region: "test-1".to_owned(),
                prefix: String::new(),
                access_key: "access".to_owned(),
                secret_key: "secret".to_owned(),
                force_path_style,
            };
            let get = client(&config, Duration::from_secs(1)).get_object();
            let soon = PresigningConfig::expires_in(Duration::from_secs(60))?;
            let signed = get.bucket("photos").key("a b").presigned(soon).await?;
            assert!(signed.uri().starts_with(expected), "{}", signed.uri());
        }
        Ok(())
    }
}
