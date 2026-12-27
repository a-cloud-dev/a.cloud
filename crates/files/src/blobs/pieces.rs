use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use acloud_base::secret::{random_token, unix_now};
use acloud_base::{Error, Result};
use bytes::Bytes;
use futures_util::{Stream, StreamExt};
use sqlx::PgConnection;
use tokio::fs::{self, File};

use super::arriving::{Place, Whole};
use super::reading_on::Checked;
use super::{BlobStream, Blobs, Name, Staged, StoredBlob, StreamError, gone};
use crate::pipeline::{read_range, write_file};

const CHUNKS_BEFORE_PIECES: &str = "uploads";
const LOOSE_FOR_SECONDS: i64 = 3600;
const REMOVED_AT_ONCE: usize = 8;
const MOST_FAILURES: u32 = 20;
const LOOSEN: &str = "INSERT INTO loose_pieces (piece, since)
    SELECT DISTINCT piece, $2 FROM unnest($1::text[]) AS loosened (piece) ORDER BY piece
    ON CONFLICT (piece) DO UPDATE SET since = excluded.since";
const TAKE: &str = include_str!("../../sql/blobs/take_loose_piece.sql");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub name: String,
    pub size: i64,
    pub hash: String,
}

pub(crate) async fn loosen(c: &mut PgConnection, pieces: &[String]) -> Result<()> {
    sqlx::query(LOOSEN)
        .bind(pieces)
        .bind(unix_now())
        .execute(c)
        .await?;
    Ok(())
}

pub(crate) async fn fasten(c: &mut PgConnection, piece: &str) -> Result<()> {
    let fastened = sqlx::query("DELETE FROM loose_pieces WHERE piece = $1")
        .bind(piece)
        .execute(c)
        .await?;
    if fastened.rows_affected() == 0 {
        return Err(Error::Storage { is_write: true });
    }
    Ok(())
}

pub(super) fn forget_older_uploads(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root.join(CHUNKS_BEFORE_PIECES)) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        let removed = std::fs::remove_dir_all(&path).or_else(|_| std::fs::remove_file(&path));
        if let Err(error) = removed {
            tracing::warn!(path = %path.display(), %error, "an upload of an older version stays");
        }
    }
}

impl Blobs {
    pub(crate) async fn keep_piece<S, E>(&self, body: S, limit: Option<i64>) -> Result<Piece>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
    {
        let name = random_token(24);
        let piece = Name::Piece(&name);
        self.claim(piece).await?;
        let taken = self.while_claimed(piece, self.take(&name, body, limit));
        match taken.await {
            Ok((size, hash)) => Ok(Piece { name, size, hash }),
            Err(error) => {
                self.discard(&[name]).await;
                Err(error)
            }
        }
    }

    async fn take<S, E>(&self, piece: &str, body: S, limit: Option<i64>) -> Result<(i64, String)>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
    {
        let Some((remote, _)) = &self.remote else {
            let mut staged = Staged {
                path: self.piece_path(piece),
                is_kept: false,
            };
            let whole = Whole {
                blake: blake3::Hasher::new(),
                tap: (),
            };
            let writing = write_file(staged.path.clone(), body, limit, false, Some(whole));
            let (written, whole) = writing.await?;
            let hash = whole.ok_or(Error::WorkerStopped)?.blake.finalize();
            staged.is_kept = true;
            return Ok((written.size, hash.to_hex().to_string()));
        };
        let arrived = self.arrive((remote, piece), body, limit, ()).await?;
        if let Place::File(laid) = &arrived.place {
            remote.store.put(Name::Piece(piece), laid.path()).await?;
        }
        Ok((arrived.size, arrived.hash))
    }

    pub(crate) async fn join(&self, pieces: Vec<Piece>, limit: Option<i64>) -> Result<StoredBlob> {
        let is_unreadable = Arc::new(AtomicBool::new(false));
        let (blobs, failed) = (self.clone(), Arc::clone(&is_unreadable));
        let content = futures_util::stream::iter(pieces)
            .map(move |piece| Checked::new(blobs.clone(), piece, Arc::clone(&failed)).stream())
            .flatten()
            .boxed();
        match self.store(content, limit, ()).await {
            Ok((stored, ())) => Ok(stored),
            Err(_) if is_unreadable.load(Ordering::Acquire) => {
                Err(Error::Storage { is_write: false })
            }
            Err(error) => Err(error),
        }
    }

    pub(super) async fn piece(&self, piece: &Piece, range: Range<u64>) -> Result<BlobStream> {
        match &self.remote {
            Some((remote, _)) => remote.store.read(Name::Piece(&piece.name), range).await,
            None => {
                let file = File::open(self.piece_path(&piece.name)).await?;
                Ok(read_range(file.into_std().await, range, None))
            }
        }
    }

    pub(crate) async fn discard(&self, pieces: &[String]) {
        if let Err(error) = self.discard_all(pieces).await {
            tracing::warn!(%error, "pieces of an upload stay until the next sweep");
        }
    }

    async fn discard_all(&self, pieces: &[String]) -> Result<()> {
        if pieces.is_empty() {
            return Ok(());
        }
        let removals = futures_util::stream::iter(pieces.to_vec())
            .map(|piece| async move { self.remove_piece(&piece).await.map(|()| piece) })
            .buffer_unordered(REMOVED_AT_ONCE);
        let removed: Vec<Result<String>> = removals.collect().await;
        let (gone, failed): (Vec<_>, Vec<_>) = removed.into_iter().partition(Result::is_ok);
        let gone: Vec<String> = gone.into_iter().flatten().collect();
        sqlx::query("DELETE FROM loose_pieces WHERE piece = ANY($1)")
            .bind(gone)
            .execute(&mut *self.db.connection().await?)
            .await?;
        failed.into_iter().find_map(Result::err).map_or(Ok(()), Err)
    }

    pub(super) async fn sweep_pieces(&self) {
        match self.remove_loose_pieces().await {
            Ok(removed) => tracing::info!(removed, "pieces of broken uploads swept"),
            Err(error) => tracing::warn!(%error, "pieces of broken uploads were not swept"),
        }
    }

    async fn remove_loose_pieces(&self) -> Result<u64> {
        let cutoff = unix_now() - LOOSE_FOR_SECONDS;
        let (mut removed, mut failed) = (0, 0);
        while failed < MOST_FAILURES {
            let mut tx = self.db.begin();
            let taken: Option<String> = sqlx::query_scalar(TAKE)
                .bind(cutoff)
                .fetch_optional(tx.conn().await?)
                .await?;
            let Some(piece) = taken else {
                break;
            };
            match self.abandon(&piece).await {
                Ok(()) => removed += 1,
                Err(error) => {
                    tracing::warn!(%error, "a piece of a broken upload stays until the next sweep");
                    loosen(tx.conn().await?, &[piece]).await?;
                    failed += 1;
                }
            }
            tx.commit().await?;
        }
        Ok(removed)
    }

    async fn abandon(&self, piece: &str) -> Result<()> {
        match &self.remote {
            Some((remote, _)) => remote.store.abandon(Name::Piece(piece)).await,
            None => self.remove_piece(piece).await,
        }
    }

    async fn remove_piece(&self, piece: &str) -> Result<()> {
        match &self.remote {
            Some((remote, _)) => remote.store.delete(Name::Piece(piece)).await,
            None => gone(fs::remove_file(self.piece_path(piece)).await),
        }
    }

    fn piece_path(&self, piece: &str) -> PathBuf {
        self.root.join("pieces").join(piece)
    }
}
