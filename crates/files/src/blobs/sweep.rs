use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

use acloud_base::secret::unix_now;
use acloud_base::{BACKUP_LOCK, Error, Result};

use super::{Blobs, hold};

const GRACE_SECONDS: i64 = 3600;
const BATCH: i64 = 500;
const LEFTOVERS_AFTER: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const STAGED_LEFTOVERS_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

const CANDIDATES: &str = include_str!("../../sql/blobs/dead_blob_candidates.sql");

const CLAIM: &str = include_str!("../../sql/blobs/claim_dead_blob.sql");

#[derive(Clone, Copy)]
enum Outcome {
    Keep,
    Forget,
    Removed,
}

impl Blobs {
    pub async fn sweep(&self) -> Result<u64> {
        self.abort_leftovers().await;
        self.tidy_copies().await;
        self.tidy_staging().await;
        let mut guard = self.db.connection().await?.detach();
        let is_free: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock_shared($1, $2)")
            .bind(BACKUP_LOCK.0)
            .bind(BACKUP_LOCK.1)
            .fetch_one(&mut guard)
            .await?;
        if !is_free {
            tracing::info!("a backup is running, the blob sweep waits");
            return Ok(0);
        }
        let removed = self.sweep_unguarded().await;
        drop(guard);
        removed
    }

    async fn abort_leftovers(&self) {
        let Some((remote, _)) = &self.remote else {
            return;
        };
        match remote.store.abort_leftovers(LEFTOVERS_AFTER).await {
            Ok(aborted) => tracing::info!(aborted, "unfinished uploads to the blob store swept"),
            Err(error) => tracing::warn!(%error, "unfinished uploads were not swept"),
        }
    }

    async fn tidy_copies(&self) {
        if let Some((_, copies)) = &self.remote
            && let Err(error) = copies.tidy().await
        {
            tracing::warn!(%error, "the copies of remote files were not tidied");
        }
    }

    async fn tidy_staging(&self) {
        match remove_leftovers(&self.staging_directory()).await {
            Ok(removed) => tracing::info!(removed, "parts of broken uploads swept"),
            Err(error) => tracing::warn!(%error, "parts of broken uploads were not swept"),
        }
    }

    async fn sweep_unguarded(&self) -> Result<u64> {
        let cutoff = unix_now() - GRACE_SECONDS;
        let mut removed = 0_u64;
        let mut cursor = String::new();
        loop {
            let batch: Vec<String> = sqlx::query_scalar(CANDIDATES)
                .bind(cutoff)
                .bind(&cursor)
                .bind(BATCH)
                .fetch_all(&mut *self.db.connection().await?)
                .await?;
            let Some(last) = batch.last() else {
                return Ok(removed);
            };
            cursor.clone_from(last);
            for hash in &batch {
                removed += u64::from(self.sweep_one(hash, cutoff).await?);
            }
        }
    }

    async fn sweep_one(&self, hash: &str, cutoff: i64) -> Result<bool> {
        let mut tx = self.db.begin();
        let connection = tx.conn().await?;
        hold(connection, &[hash]).await?;
        let claimed: Option<bool> = sqlx::query_scalar(CLAIM)
            .bind(hash)
            .bind(cutoff)
            .fetch_optional(connection)
            .await?;
        let outcome = match claimed {
            None => Outcome::Keep,
            Some(true) => Outcome::Forget,
            Some(false) => self.dispose(hash).await?,
        };
        if !matches!(outcome, Outcome::Keep) {
            tx.commit().await?;
        }
        Ok(matches!(outcome, Outcome::Removed))
    }

    async fn dispose(&self, hash: &str) -> Result<Outcome> {
        let path = match self.path(hash) {
            Ok(path) => path,
            Err(Error::Invalid { .. }) => return Ok(Outcome::Forget),
            Err(error) => return Err(error),
        };
        match tokio::fs::metadata(&path).await {
            Ok(metadata) => {
                let age = metadata.modified()?.elapsed().unwrap_or(Duration::ZERO);
                if age < Duration::from_secs(GRACE_SECONDS.unsigned_abs()) {
                    return Ok(Outcome::Keep);
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if self.remote.is_none() {
                    return Ok(Outcome::Forget);
                }
            }
            Err(error) => return Err(error.into()),
        }
        if let Some((_, copies)) = &self.remote
            && !copies.remove(hash).await?
        {
            return Ok(Outcome::Keep);
        }
        self.remove(hash).await?;
        Ok(Outcome::Removed)
    }

    async fn remove(&self, hash: &str) -> Result<()> {
        let target = self.path(hash)?;
        if let Some((remote, _)) = &self.remote {
            remote.store.delete(hash).await?;
        }
        match tokio::fs::remove_file(target).await {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }
}

async fn remove_leftovers(staging: &Path) -> Result<u64> {
    let mut removed = 0;
    let mut files = tokio::fs::read_dir(staging).await?;
    while let Some(file) = files.next_entry().await? {
        match remove_leftover(&file.path()).await {
            Ok(is_removed) => removed += u64::from(is_removed),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(removed)
}

async fn remove_leftover(file: &Path) -> std::io::Result<bool> {
    let metadata = tokio::fs::symlink_metadata(file).await?;
    let age = metadata.modified()?.elapsed().unwrap_or(Duration::ZERO);
    if !metadata.is_file() || age < STAGED_LEFTOVERS_AFTER {
        return Ok(false);
    }
    tokio::fs::remove_file(file).await?;
    Ok(true)
}
