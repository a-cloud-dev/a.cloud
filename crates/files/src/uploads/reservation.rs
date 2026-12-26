use std::path::Path;
use std::time::{Duration, Instant};

use acloud_base::secret::unix_now;
use acloud_base::{Db, Error, Result, Tx};
use bytes::Bytes;
use futures_util::{Stream, StreamExt};
use tokio::fs;

use super::{TEMP_PREFIX, Upload, Uploads, not_found};
use crate::blobs::StreamError;

const MOST_AHEAD: i64 = 4 * 1024 * 1024;
const SHARE_AHEAD: i64 = 32;
const RENEW_EVERY: Duration = Duration::from_secs(5 * 60);
const FORGOTTEN_AFTER_SECONDS: i64 = 60 * 60;
const HELD: &str =
    "SELECT COALESCE(sum(bytes), 0)::bigint FROM upload_reservations WHERE user_id = $1";
const OPEN: &str = "INSERT INTO upload_reservations (user_id, upload, bytes, renewed_at)
    VALUES ($1, $2, 0, $3) RETURNING id";
const GROW: &str =
    "UPDATE upload_reservations SET bytes = bytes + $2, renewed_at = $3 WHERE id = $1";
const CLOSE: &str = "DELETE FROM upload_reservations WHERE id = $1";
const FORGOTTEN: &str =
    "SELECT id, user_id, upload FROM upload_reservations WHERE renewed_at <= $1 ORDER BY id";
const FORGET: &str = "DELETE FROM upload_reservations WHERE id = ANY($1) AND renewed_at <= $2";

#[derive(Clone, Copy)]
pub(super) enum Sending<'a> {
    Piece { of: Upload<'a>, name: &'a str },
    Whole { person: i64 },
}

pub(super) struct Reservation<'a> {
    uploads: &'a Uploads,
    sending: Sending<'a>,
    limit: i64,
    row: Row,
    bytes: i64,
    arrived: i64,
    renewed: Instant,
    refused: Option<Error>,
}

struct Row {
    db: Db,
    id: i64,
    is_open: bool,
}

const fn queue_of(person: i64) -> i64 {
    i64::MIN + person
}

const fn ahead(room: i64) -> i64 {
    let share = room / SHARE_AHEAD;
    if share < MOST_AHEAD {
        share
    } else {
        MOST_AHEAD
    }
}

fn require_one(done: &sqlx::postgres::PgQueryResult) -> Result<()> {
    if done.rows_affected() == 1 {
        Ok(())
    } else {
        Err(Error::Busy)
    }
}

impl<'a> Sending<'a> {
    const fn person(self) -> i64 {
        match self {
            Self::Piece { of, .. } => of.person,
            Self::Whole { person } => person,
        }
    }

    const fn upload(self) -> Option<&'a str> {
        match self {
            Self::Piece { of, .. } => Some(of.name),
            Self::Whole { .. } => None,
        }
    }

    async fn stored_beside(self, uploads: &Uploads) -> Result<i64> {
        match self {
            Self::Piece { of, name } => uploads.stored_beside(of, name).await,
            Self::Whole { person } => uploads.open_bytes(person, None).await,
        }
    }
}

impl Row {
    async fn close(&mut self) {
        match remove(&self.db, self.id).await {
            Ok(()) => self.is_open = false,
            Err(error) => tracing::warn!(%error, "a reservation of an upload waits for the sweep"),
        }
    }
}

impl Drop for Row {
    fn drop(&mut self) {
        if !self.is_open {
            return;
        }
        let (db, id) = (self.db.clone(), self.id);
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                if let Err(error) = remove(&db, id).await {
                    tracing::warn!(%error, "a reservation of an upload waits for the sweep");
                }
            });
        }
    }
}

async fn remove(db: &Db, id: i64) -> Result<()> {
    let mut c = db.connection().await?;
    sqlx::query(CLOSE).bind(id).execute(&mut *c).await?;
    Ok(())
}

impl<'a> Reservation<'a> {
    pub(super) async fn open(
        uploads: &'a Uploads,
        sending: Sending<'a>,
        limit: i64,
        declared: Option<i64>,
    ) -> Result<Self> {
        let mut tx = uploads.db.begin();
        tx.hold(&[queue_of(sending.person())]).await?;
        let id: i64 = sqlx::query_scalar(OPEN)
            .bind(sending.person())
            .bind(sending.upload())
            .bind(unix_now())
            .fetch_one(tx.conn().await?)
            .await?;
        let mut new = Self {
            uploads,
            sending,
            limit,
            row: Row {
                db: uploads.db.clone(),
                id,
                is_open: false,
            },
            bytes: 0,
            arrived: 0,
            renewed: Instant::now(),
            refused: None,
        };
        let bytes = match declared {
            Some(size) => new.grown(&mut tx, size.max(0), |_| 0).await?,
            None => new.grown(&mut tx, 0, ahead).await?,
        };
        new.row.is_open = true;
        tx.commit().await?;
        new.bytes = bytes;
        Ok(new)
    }

    pub(super) const fn id(&self) -> i64 {
        self.row.id
    }

    pub(super) fn counting<S, E>(
        &mut self,
        body: S,
    ) -> impl Stream<Item = std::result::Result<Bytes, StreamError>>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
    {
        futures_util::stream::try_unfold(
            (Box::pin(body), self),
            |(mut body, reservation)| async move {
                let Some(next) = body.next().await else {
                    return Ok(None);
                };
                let bytes = next.map_err(Into::<StreamError>::into)?;
                if let Err(error) = reservation.cover(bytes.len()).await {
                    reservation.refused = Some(error);
                    return Err(StreamError::from("there is no room for the piece"));
                }
                Ok(Some((bytes, (body, reservation))))
            },
        )
    }

    pub(super) fn refused(&mut self) -> Result<()> {
        self.refused.take().map_or(Ok(()), Err)
    }

    async fn cover(&mut self, more: usize) -> Result<()> {
        let more = i64::try_from(more).unwrap_or(i64::MAX);
        self.arrived = self.arrived.saturating_add(more);
        let missing = (self.arrived - self.bytes).max(0);
        if missing == 0 && self.renewed.elapsed() < RENEW_EVERY {
            return Ok(());
        }
        let mut tx = self.uploads.db.begin();
        tx.hold(&[queue_of(self.sending.person())]).await?;
        let bytes = self.grown(&mut tx, missing, ahead).await?;
        tx.commit().await?;
        self.bytes = bytes;
        self.renewed = Instant::now();
        Ok(())
    }

    async fn grown(&self, tx: &mut Tx, needed: i64, ahead: fn(i64) -> i64) -> Result<i64> {
        let held: i64 = sqlx::query_scalar(HELD)
            .bind(self.sending.person())
            .fetch_one(tx.conn().await?)
            .await?;
        let stored = self.sending.stored_beside(self.uploads).await?;
        let room = self.limit.saturating_sub(stored).saturating_sub(held);
        if needed > room {
            return Err(Error::QuotaExceeded);
        }
        let more = needed + ahead(room - needed);
        let done = sqlx::query(GROW)
            .bind(self.row.id)
            .bind(more)
            .bind(unix_now())
            .execute(tx.conn().await?)
            .await?;
        require_one(&done)?;
        Ok(self.bytes + more)
    }

    pub(super) async fn finish(&mut self, from: &Path, to: &Path) -> Result<()> {
        let mut tx = self.uploads.db.begin();
        tx.hold(&[queue_of(self.sending.person())]).await?;
        let done = sqlx::query(CLOSE)
            .bind(self.row.id)
            .execute(tx.conn().await?)
            .await?;
        require_one(&done)?;
        fs::rename(from, to).await.map_err(not_found)?;
        tx.commit().await?;
        self.row.is_open = false;
        Ok(())
    }

    pub(super) async fn give_back(mut self) {
        self.row.close().await;
    }
}

pub(super) async fn sweep(uploads: &Uploads) -> Result<()> {
    let forgotten_at = unix_now() - FORGOTTEN_AFTER_SECONDS;
    let mut c = uploads.db.connection().await?;
    let forgotten: Vec<(i64, i64, Option<String>)> = sqlx::query_as(FORGOTTEN)
        .bind(forgotten_at)
        .fetch_all(&mut *c)
        .await?;
    drop(c);
    let mut ids = Vec::with_capacity(forgotten.len());
    for (id, person, name) in forgotten {
        if let Some(name) = &name {
            let folder = uploads.folder(Upload { person, name })?;
            super::discard(&folder.join(format!("{TEMP_PREFIX}{id}"))).await;
        }
        ids.push(id);
    }
    let mut c = uploads.db.connection().await?;
    sqlx::query(FORGET)
        .bind(ids)
        .bind(forgotten_at)
        .execute(&mut *c)
        .await?;
    Ok(())
}
