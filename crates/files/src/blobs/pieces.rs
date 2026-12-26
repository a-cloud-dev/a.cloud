use std::path::PathBuf;

use acloud_base::secret::{random_token, unix_now};
use acloud_base::{Error, Result};
use bytes::Bytes;
use futures_util::{Stream, StreamExt, TryStreamExt};
use sqlx::PgConnection;
use tokio::fs::{self, File};

use super::arriving::Place;
use super::{BlobStream, Blobs, Name, Staged, StoredBlob, StreamError, gone};
use crate::pipeline::{read_range, write_file};

const LOOSE_FOR_SECONDS: i64 = 3600;
const REMOVED_AT_ONCE: usize = 8;
const LOOSEN: &str = "INSERT INTO loose_pieces (piece, since)
    SELECT DISTINCT piece, $2 FROM unnest($1::text[]) AS loosened (piece) ORDER BY piece
    ON CONFLICT (piece) DO UPDATE SET since = excluded.since";
const TAKE: &str = include_str!("../../sql/blobs/take_loose_piece.sql");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub name: String,
    pub size: i64,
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
            Ok(size) => Ok(Piece { name, size }),
            Err(error) => {
                self.discard(&[name]).await;
                Err(error)
            }
        }
    }

    async fn take<S, E>(&self, piece: &str, body: S, limit: Option<i64>) -> Result<i64>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
    {
        let Some((remote, _)) = &self.remote else {
            let mut staged = Staged {
                path: self.piece_path(piece),
                is_kept: false,
            };
            let writing = write_file(staged.path.clone(), body, limit, false, None::<()>);
            let (written, _) = writing.await?;
            staged.is_kept = true;
            return Ok(written.size);
        };
        let arrived = self.arrive((remote, piece), body, limit, ()).await?;
        if let Place::File(staged) = &arrived.place {
            remote.store.put(Name::Piece(piece), &staged.path).await?;
        }
        Ok(arrived.size)
    }

    pub(crate) async fn join(&self, pieces: Vec<Piece>, limit: Option<i64>) -> Result<StoredBlob> {
        let expected: i64 = pieces.iter().map(|piece| piece.size).sum();
        let blobs = self.clone();
        let content: BlobStream = futures_util::stream::iter(pieces)
            .then(move |piece| {
                let blobs = blobs.clone();
                async move { blobs.piece(&piece).await.map_err(std::io::Error::other) }
            })
            .try_flatten()
            .boxed();
        let (stored, ()) = self.store(content, limit, ()).await?;
        if stored.size != expected {
            return Err(Error::Storage { is_write: false });
        }
        Ok(stored)
    }

    async fn piece(&self, piece: &Piece) -> Result<BlobStream> {
        let range = 0..piece.size.unsigned_abs();
        if range.is_empty() {
            return Ok(Box::pin(futures_util::stream::empty()));
        }
        match &self.remote {
            Some((remote, _)) => remote.store.read(Name::Piece(&piece.name), range).await,
            None => {
                let file = File::open(self.piece_path(&piece.name)).await?;
                Ok(read_range(file.into_std().await, range))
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
        let mut removed = 0;
        loop {
            let mut tx = self.db.begin();
            let taken: Option<String> = sqlx::query_scalar(TAKE)
                .bind(cutoff)
                .fetch_optional(tx.conn().await?)
                .await?;
            let Some(piece) = taken else {
                return Ok(removed);
            };
            match &self.remote {
                Some((remote, _)) => remote.store.abandon(Name::Piece(&piece)).await?,
                None => self.remove_piece(&piece).await?,
            }
            tx.commit().await?;
            removed += 1;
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
