use std::future::Future;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use bytes::Bytes;
use futures_util::Stream;
use sqlx::PgPool;
use tokio::fs::{self, File};

use crate::error::{Error, Result};
use crate::pipeline::{BlobStream, Tap, read_range, write_file};
use crate::secret::{random_token, unix_now};
use crate::transfers::TransferGuard;

const JOIN_BUFFER: usize = 1024 * 1024;
const HASH_LENGTH: usize = 64;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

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
        let base = format!("blobs/{}/{}/{hash}", &hash[..2], &hash[2..4]);
        let trimmed = self.prefix.trim_matches('/');
        if trimmed.is_empty() {
            base
        } else {
            format!("{trimmed}/{base}")
        }
    }
}

pub trait RemoteBlobStore: Send + Sync + std::fmt::Debug {
    fn backend_name(&self) -> &'static str;
    fn put<'a>(&'a self, hash: &'a str, file: PathBuf) -> BoxFuture<'a, Result<()>>;
    fn get_range<'a>(
        &'a self,
        hash: &'a str,
        start: u64,
        length: u64,
        transfer: Option<TransferGuard>,
    ) -> BoxFuture<'a, Result<BlobStream>>;
    fn download_to_file<'a>(&'a self, hash: &'a str, dest: PathBuf) -> BoxFuture<'a, Result<()>>;
    fn delete<'a>(&'a self, hash: &'a str) -> BoxFuture<'a, Result<()>>;
}

#[derive(Clone, Debug, Default)]
pub enum BlobBackend {
    #[default]
    LocalFs,
    Remote(Arc<dyn RemoteBlobStore>),
}

#[derive(Clone, Debug)]
pub struct Blobs {
    blobs: PathBuf,
    staging: PathBuf,
    registry: Option<PgPool>,
    backend: BlobBackend,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredBlob {
    pub hash: String,
    pub size: i64,
}

struct Staged {
    path: PathBuf,
    is_kept: bool,
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.is_kept
            && let Err(error) = std::fs::remove_file(&self.path)
            && error.kind() != ErrorKind::NotFound
        {
            tracing::warn!(path = %self.path.display(), %error, "could not remove a staged upload");
        }
    }
}

impl Blobs {
    pub fn open(root: &Path) -> Result<Self> {
        let blobs = root.join("blobs");
        let staging = root.join("staging");
        std::fs::create_dir_all(&blobs)?;
        std::fs::create_dir_all(&staging)?;
        Ok(Self {
            blobs,
            staging,
            registry: None,
            backend: BlobBackend::LocalFs,
        })
    }

    pub fn with_remote(mut self, remote: Arc<dyn RemoteBlobStore>) -> Self {
        self.backend = BlobBackend::Remote(remote);
        self
    }

    pub fn backend_name(&self) -> &'static str {
        match &self.backend {
            BlobBackend::LocalFs => "local_fs",
            BlobBackend::Remote(remote) => remote.backend_name(),
        }
    }

    pub(crate) fn with_registry(self, registry: PgPool) -> Self {
        Self {
            registry: Some(registry),
            ..self
        }
    }

    pub async fn store<S, E>(&self, chunks: S, limit: Option<i64>) -> Result<StoredBlob>
    where
        S: Stream<Item = std::result::Result<Bytes, E>>,
        E: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        self.store_tapped(chunks, limit, None::<()>)
            .await
            .map(|(stored, _)| stored)
    }

    pub async fn store_tapped<S, E, T>(
        &self,
        chunks: S,
        limit: Option<i64>,
        tap: Option<T>,
    ) -> Result<(StoredBlob, Option<T>)>
    where
        S: Stream<Item = std::result::Result<Bytes, E>>,
        E: Into<Box<dyn std::error::Error + Send + Sync>>,
        T: Tap,
    {
        let mut staged = self.stage();
        let (written, tap) = write_file(staged.path.clone(), chunks, limit, true, tap).await?;
        let hash = written.hash.ok_or(Error::WorkerStopped)?;
        let stored = self.adopt(&mut staged, hash, written.size).await?;

        Ok((stored, tap))
    }

    pub async fn read(&self, hash: &str, start: u64, length: u64) -> Result<BlobStream> {
        self.read_with(hash, start, length, None).await
    }

    pub async fn read_with(
        &self,
        hash: &str,
        start: u64,
        length: u64,
        transfer: Option<TransferGuard>,
    ) -> Result<BlobStream> {
        let local_path = self.path(hash)?;
        if let BlobBackend::Remote(remote) = &self.backend {
            if let Ok(file) = File::open(&local_path).await {
                return Ok(read_range(file.into_std().await, start, length, transfer));
            }
            return remote.get_range(hash, start, length, transfer).await;
        }
        let file = self.open_blob(hash).await?.into_std().await;

        Ok(read_range(file, start, length, transfer))
    }

    pub async fn join(&self, parts: &[PathBuf], limit: Option<i64>) -> Result<StoredBlob> {
        let mut staged = self.stage();
        let (path, parts) = (staged.path.clone(), parts.to_vec());
        let (hash, size) = tokio::task::spawn_blocking(move || assemble(&path, &parts, limit))
            .await
            .map_err(|_| Error::WorkerStopped)??;

        self.adopt(&mut staged, hash, size).await
    }

    pub async fn open_blob(&self, hash: &str) -> Result<File> {
        let target = self.path(hash)?;
        match File::open(&target).await {
            Ok(file) => Ok(file),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let BlobBackend::Remote(remote) = &self.backend else {
                    return Err(Error::NotFound);
                };
                let mut staged = self.stage();
                remote.download_to_file(hash, staged.path.clone()).await?;
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).await?;
                }
                let _ = fs::rename(&staged.path, &target).await;
                staged.is_kept = true;
                File::open(&target).await.map_err(Into::into)
            }
            Err(error) => Err(error.into()),
        }
    }

    pub async fn remove(&self, hash: &str) -> Result<()> {
        let target = self.path(hash)?;
        if let BlobBackend::Remote(remote) = &self.backend {
            remote.delete(hash).await?;
        }
        match fs::remove_file(target).await {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    pub fn path(&self, hash: &str) -> Result<PathBuf> {
        if hash.len() != HASH_LENGTH || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(Error::invalid("blob", "not a content hash"));
        }
        Ok(self.blobs.join(&hash[..2]).join(&hash[2..4]).join(hash))
    }

    pub(crate) fn staging_directory(&self) -> &Path {
        &self.staging
    }

    fn stage(&self) -> Staged {
        Staged {
            path: self.staging.join(random_token(24)),
            is_kept: false,
        }
    }

    async fn adopt(&self, staged: &mut Staged, hash: String, size: i64) -> Result<StoredBlob> {
        let target = self.path(&hash)?;
        if let BlobBackend::Remote(remote) = &self.backend {
            remote.put(&hash, staged.path.clone()).await?;
            if let Some(registry) = &self.registry {
                register_blob(registry, &hash).await?;
            }
            return Ok(StoredBlob { hash, size });
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).await?;
        }
        match &self.registry {
            Some(registry) => register_and_rename(registry, &hash, &staged.path, &target).await?,
            None => fs::rename(&staged.path, &target).await?,
        }
        staged.is_kept = true;
        Ok(StoredBlob { hash, size })
    }
}

pub(crate) const LOCK_BLOB: &str = "SELECT pg_advisory_xact_lock(1, hashtext($1))::text";

async fn register_blob(registry: &PgPool, hash: &str) -> Result<()> {
    let mut tx = registry.begin().await?;
    sqlx::query(LOCK_BLOB)
        .bind(hash)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO dead_blobs (blob, dead_since) VALUES ($1, $2) \
         ON CONFLICT (blob) DO UPDATE SET dead_since = excluded.dead_since",
    )
    .bind(hash)
    .bind(unix_now())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn register_and_rename(registry: &PgPool, hash: &str, from: &Path, to: &Path) -> Result<()> {
    let mut tx = registry.begin().await?;
    sqlx::query(LOCK_BLOB)
        .bind(hash)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO dead_blobs (blob, dead_since) VALUES ($1, $2) \
         ON CONFLICT (blob) DO UPDATE SET dead_since = excluded.dead_since",
    )
    .bind(hash)
    .bind(unix_now())
    .execute(&mut *tx)
    .await?;
    fs::rename(from, to).await?;
    tx.commit().await?;
    Ok(())
}

fn assemble(path: &Path, parts: &[PathBuf], limit: Option<i64>) -> Result<(String, i64)> {
    let mut file = std::fs::File::create(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut size = 0_i64;
    let mut buffer = vec![0_u8; JOIN_BUFFER];
    for part in parts {
        let mut source = std::fs::File::open(part)?;
        loop {
            let read = source.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            size += i64::try_from(read).unwrap_or(i64::MAX);
            if limit.is_some_and(|limit| size > limit) {
                return Err(Error::QuotaExceeded);
            }
            hasher.update(&buffer[..read]);
            file.write_all(&buffer[..read])?;
        }
    }
    file.sync_data()?;

    Ok((hasher.finalize().to_hex().to_string(), size))
}
