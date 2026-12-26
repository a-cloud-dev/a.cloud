use acloud_base::{Error, Result, read_failure};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use bytes::{Bytes, BytesMut};
use futures_util::{Stream, StreamExt};
use tokio::task::JoinHandle;

use super::{CHUNK_BYTES, reserve_write};
use crate::blobs::Tap;

const WRITEBACK_BYTES: usize = 8 * 1024 * 1024;

pub(crate) struct Written {
    pub size: i64,
    pub hash: Option<String>,
}

type Pending = JoinHandle<std::io::Result<()>>;

struct Digest<T> {
    blake: Option<blake3::Hasher>,
    tap: Option<T>,
}

impl<T: Tap> Digest<T> {
    fn update(&mut self, bytes: &[u8]) {
        if let Some(blake) = self.blake.as_mut() {
            blake.update(bytes);
        }
        if let Some(tap) = self.tap.as_mut() {
            tap.update(bytes);
        }
    }
}

struct Writer<T> {
    file: Arc<std::fs::File>,
    digest: Option<Arc<Mutex<Digest<T>>>>,
    is_durable: bool,
    writing: Option<Pending>,
    hashing: Option<Pending>,
    syncing: Option<Pending>,
    unsynced: usize,
}

async fn settle(job: Option<Pending>) -> std::io::Result<()> {
    match job {
        Some(handle) => handle.await.map_err(std::io::Error::other)?,
        None => Ok(()),
    }
}

impl<T: Tap> Writer<T> {
    async fn push(&mut self, chunk: Bytes) -> Result<()> {
        let permit = Arc::new(reserve_write(chunk.len()).await?);
        settle(self.writing.take()).await?;
        settle(self.hashing.take()).await?;
        self.start_writeback().await?;
        self.unsynced += chunk.len();
        if let Some(digest) = &self.digest {
            let (digest, chunk, permit) = (Arc::clone(digest), chunk.clone(), Arc::clone(&permit));
            self.hashing = Some(tokio::task::spawn_blocking(move || {
                let _permit = permit;
                digest
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .update(&chunk);
                Ok(())
            }));
        }
        let file = Arc::clone(&self.file);
        self.writing = Some(tokio::task::spawn_blocking(move || {
            let _permit = permit;
            (&*file).write_all(&chunk)
        }));

        Ok(())
    }

    async fn start_writeback(&mut self) -> std::io::Result<()> {
        let is_idle = self.syncing.as_ref().is_none_or(JoinHandle::is_finished);
        if !self.is_durable || self.unsynced < WRITEBACK_BYTES || !is_idle {
            return Ok(());
        }
        settle(self.syncing.take()).await?;
        let file = Arc::clone(&self.file);
        self.unsynced = 0;
        self.syncing = Some(tokio::task::spawn_blocking(move || file.sync_data()));

        Ok(())
    }

    async fn settle_all(&mut self) -> std::io::Result<()> {
        let writing = settle(self.writing.take()).await;
        let hashing = settle(self.hashing.take()).await;
        let syncing = settle(self.syncing.take()).await;

        writing.and(hashing).and(syncing)
    }

    async fn finish(self) -> Result<(Option<String>, Option<T>)> {
        tokio::task::spawn_blocking(move || {
            if self.is_durable {
                self.file.sync_data()?;
            }
            let Some(digest) = self.digest else {
                return Ok((None, None));
            };
            let mut digest = digest.lock().unwrap_or_else(PoisonError::into_inner);
            let hash = digest
                .blake
                .as_ref()
                .map(|blake| blake.finalize().to_hex().to_string());

            Ok((hash, digest.tap.take()))
        })
        .await
        .map_err(|_| Error::WorkerStopped)?
    }
}

pub(crate) async fn write_file<S, E, T>(
    path: PathBuf,
    chunks: S,
    limit: Option<i64>,
    is_hashed: bool,
    tap: Option<T>,
) -> Result<(Written, Option<T>)>
where
    S: Stream<Item = std::result::Result<Bytes, E>>,
    E: Into<Box<dyn std::error::Error + Send + Sync>>,
    T: Tap,
{
    let file = tokio::task::spawn_blocking(move || std::fs::File::create(path))
        .await
        .map_err(|_| Error::WorkerStopped)??;
    write_into(file, chunks, limit, is_hashed, tap).await
}

pub(crate) async fn write_into<S, E, T>(
    file: std::fs::File,
    chunks: S,
    limit: Option<i64>,
    is_hashed: bool,
    tap: Option<T>,
) -> Result<(Written, Option<T>)>
where
    S: Stream<Item = std::result::Result<Bytes, E>>,
    E: Into<Box<dyn std::error::Error + Send + Sync>>,
    T: Tap,
{
    let mut writer = Writer {
        file: Arc::new(file),
        digest: (is_hashed || tap.is_some()).then(|| {
            Arc::new(Mutex::new(Digest {
                blake: is_hashed.then(blake3::Hasher::new),
                tap,
            }))
        }),
        is_durable: is_hashed,
        writing: None,
        hashing: None,
        syncing: None,
        unsynced: 0,
    };
    let fed = feed(chunks, &mut writer, limit).await;
    let finished = writer.settle_all().await;
    let size = fed?;
    finished?;
    let (hash, tap) = writer.finish().await?;

    Ok((Written { size, hash }, tap))
}

async fn feed<S, E, T>(chunks: S, writer: &mut Writer<T>, limit: Option<i64>) -> Result<i64>
where
    S: Stream<Item = std::result::Result<Bytes, E>>,
    E: Into<Box<dyn std::error::Error + Send + Sync>>,
    T: Tap,
{
    let mut chunks = std::pin::pin!(chunks);
    let mut pending = BytesMut::new();
    let mut size = 0_i64;
    let mut is_warm = false;
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|error| read_failure(error.into()))?;
        size = size.saturating_add(i64::try_from(chunk.len()).unwrap_or(i64::MAX));
        if limit.is_some_and(|limit| size > limit) {
            return Err(Error::QuotaExceeded);
        }
        if pending.is_empty() && chunk.len() >= CHUNK_BYTES {
            writer.push(chunk).await?;
            continue;
        }
        if is_warm && pending.is_empty() {
            pending.reserve(CHUNK_BYTES + chunk.len());
        }
        pending.extend_from_slice(&chunk);
        if pending.len() >= CHUNK_BYTES {
            writer.push(pending.split().freeze()).await?;
            is_warm = true;
        }
    }
    if !pending.is_empty() {
        writer.push(pending.freeze()).await?;
    }

    Ok(size)
}
