use std::cmp::Ordering;

use acloud_base::secret::unix_now;
use acloud_base::{Db, Error, Result, Tx};
use bytes::Bytes;
use futures_util::Stream;

use crate::blobs::pieces::{Piece, fasten, loosen};
use crate::blobs::{Blobs, StoredBlob, StreamError};

mod reservation;
mod whole;

use reservation::{Reservation, Sending};

const MAX_NAME_LENGTH: usize = 128;
const STALE_AFTER_SECONDS: i64 = 24 * 60 * 60;
const MAX_OPEN_UPLOADS: i64 = 64;
const MAX_CHUNKS: i64 = 10_000;

const SIBLINGS: &str = include_str!("../sql/uploads/siblings.sql");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub name: String,
    pub size: i64,
}

type Row = (Option<String>, Option<String>, Option<i64>, Option<String>);

#[derive(Clone, Debug)]
pub struct Uploads {
    db: Db,
    blobs: Blobs,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Space {
    pub limit: Option<i64>,
    pub declared: Option<i64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Upload<'a> {
    pub person: i64,
    pub name: &'a str,
}

fn validate(field: &'static str, name: &str) -> Result<()> {
    let is_valid = (1..=MAX_NAME_LENGTH).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    if is_valid {
        Ok(())
    } else {
        Err(Error::invalid(
            field,
            "use 1 to 128 letters, digits, dashes or underscores",
        ))
    }
}

fn compare_chunks(left: &Chunk, right: &Chunk) -> Ordering {
    let key = |name: &str| {
        (
            name.trim_start_matches('0').len(),
            name.trim_start_matches('0').to_owned(),
        )
    };
    key(&left.name)
        .cmp(&key(&right.name))
        .then_with(|| left.name.cmp(&right.name))
}

fn sorted(mut chunks: Vec<(Chunk, Piece)>) -> Vec<(Chunk, Piece)> {
    let is_numeric = chunks
        .iter()
        .all(|(chunk, _)| chunk.name.bytes().all(|byte| byte.is_ascii_digit()));
    if is_numeric {
        chunks.sort_by(|(left, _), (right, _)| compare_chunks(left, right));
    } else {
        chunks.sort_by(|(left, _), (right, _)| left.name.cmp(&right.name));
    }
    chunks
}

impl Upload<'_> {
    fn check(self) -> Result<()> {
        validate("upload", self.name)
    }
}

impl Uploads {
    pub const fn new(db: Db, blobs: Blobs) -> Self {
        Self { db, blobs }
    }

    pub async fn begin(&self, upload: Upload<'_>) -> Result<()> {
        self.begin_capped(upload, None).await
    }

    pub async fn begin_capped(&self, upload: Upload<'_>, cap: Option<i64>) -> Result<()> {
        upload.check()?;
        let mut connection = self.db.connection().await?;
        let open: i64 = sqlx::query_scalar("SELECT count(*) FROM open_uploads WHERE person = $1")
            .bind(upload.person)
            .fetch_one(&mut *connection)
            .await?;
        if open >= MAX_OPEN_UPLOADS {
            return Err(Error::QuotaExceeded);
        }
        let begun = sqlx::query(
            "INSERT INTO open_uploads (person, name, changed_at, cap) VALUES ($1, $2, $3, $4)
             ON CONFLICT DO NOTHING",
        )
        .bind(upload.person)
        .bind(upload.name)
        .bind(unix_now())
        .bind(cap)
        .execute(&mut *connection)
        .await?;
        if begun.rows_affected() == 0 {
            return Err(Error::AlreadyExists(upload.name.to_owned()));
        }
        Ok(())
    }

    pub async fn put_chunk<S, E>(
        &self,
        upload: Upload<'_>,
        chunk: &str,
        body: S,
        space: Space,
    ) -> Result<()>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
    {
        validate("chunk", chunk)?;
        let cap = self.require_open(upload, chunk).await?;
        let limit = space.limit.into_iter().chain(cap).min();
        let mut reservation = match limit {
            Some(limit) => {
                let piece = Sending::Piece {
                    of: upload,
                    name: chunk,
                };
                let open = Reservation::open(&self.db, piece, limit, space.declared);
                Some(open.await?)
            }
            None => None,
        };
        let stored = self
            .receive((upload, chunk), body, reservation.as_mut())
            .await;
        if stored.is_err()
            && let Some(reservation) = reservation
        {
            reservation.give_back().await;
        }
        stored
    }

    async fn require_open(&self, upload: Upload<'_>, chunk: &str) -> Result<Option<i64>> {
        upload.check()?;
        let (is_open, siblings, cap): (bool, i64, Option<i64>) = sqlx::query_as(SIBLINGS)
            .bind(upload.person)
            .bind(upload.name)
            .bind(chunk)
            .fetch_one(&mut *self.db.connection().await?)
            .await?;
        if !is_open {
            return Err(Error::NotFound);
        }
        if siblings >= MAX_CHUNKS {
            return Err(Error::QuotaExceeded);
        }
        Ok(cap)
    }

    async fn receive<S, E>(
        &self,
        place: (Upload<'_>, &str),
        body: S,
        mut reservation: Option<&mut Reservation<'_>>,
    ) -> Result<()>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
    {
        let piece = match reservation.as_deref_mut() {
            Some(reservation) => {
                let kept = self
                    .blobs
                    .sent_by(place.0.person)
                    .keep_piece(reservation.counting(body), None)
                    .await;
                reservation.refused()?;
                kept?
            }
            None => {
                let blobs = self.blobs.sent_by(place.0.person);
                blobs.keep_piece(body, None).await?
            }
        };
        let (loose, named) = match self.name_piece(place, &piece, reservation).await {
            Ok(replaced) => (replaced, Ok(())),
            Err(error) => (vec![piece.name], Err(error)),
        };
        self.blobs.discard(&loose).await;
        named
    }

    async fn name_piece(
        &self,
        (upload, chunk): (Upload<'_>, &str),
        piece: &Piece,
        reservation: Option<&mut Reservation<'_>>,
    ) -> Result<Vec<String>> {
        let mut tx = self.db.begin();
        if let Some(reservation) = &reservation {
            reservation.close_in(&mut tx).await?;
        }
        change(&mut tx, upload).await?;
        let replaced = unname(&mut tx, upload, Some(chunk)).await?;
        let connection = tx.conn().await?;
        fasten(connection, &piece.name).await?;
        sqlx::query(
            "INSERT INTO upload_pieces (person, upload, chunk, piece, size, hash)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(upload.person)
        .bind(upload.name)
        .bind(chunk)
        .bind(&piece.name)
        .bind(piece.size)
        .bind(&piece.hash)
        .execute(connection)
        .await?;
        tx.commit().await?;
        if let Some(reservation) = reservation {
            reservation.closed();
        }
        Ok(replaced)
    }

    async fn pieces(&self, upload: Upload<'_>) -> Result<Vec<(Chunk, Piece)>> {
        upload.check()?;
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT p.chunk, p.piece, p.size, p.hash FROM open_uploads u
             LEFT JOIN upload_pieces p ON p.person = u.person AND p.upload = u.name
             WHERE u.person = $1 AND u.name = $2",
        )
        .bind(upload.person)
        .bind(upload.name)
        .fetch_all(&mut *self.db.connection().await?)
        .await?;
        if rows.is_empty() {
            return Err(Error::NotFound);
        }
        let named = |(chunk, name, size, hash): Row| {
            let (name, size, hash) = (name?, size?, hash?);
            let chunk = Chunk { name: chunk?, size };
            Some((chunk, Piece { name, size, hash }))
        };
        Ok(sorted(rows.into_iter().filter_map(named).collect()))
    }

    pub async fn chunks(&self, upload: Upload<'_>) -> Result<Vec<Chunk>> {
        let pieces = self.pieces(upload).await?;
        Ok(pieces.into_iter().map(|(chunk, _)| chunk).collect())
    }

    pub async fn assemble(
        &self,
        upload: Upload<'_>,
        size: Option<i64>,
        limit: Option<i64>,
    ) -> Result<StoredBlob> {
        let pieces: Vec<Piece> = self
            .pieces(upload)
            .await?
            .into_iter()
            .map(|(_, piece)| piece)
            .collect();
        let total: i64 = pieces.iter().map(|piece| piece.size).sum();
        if size.is_some_and(|expected| expected != total) {
            return Err(Error::invalid(
                "size",
                "the chunks do not add up to the expected size",
            ));
        }
        self.blobs.sent_by(upload.person).join(pieces, limit).await
    }

    pub async fn delete_chunk(&self, upload: Upload<'_>, chunk: &str) -> Result<()> {
        validate("chunk", chunk)?;
        let mut tx = self.db.begin();
        change(&mut tx, upload).await?;
        let removed = unname(&mut tx, upload, Some(chunk)).await?;
        if removed.is_empty() {
            return Err(Error::NotFound);
        }
        tx.commit().await?;
        self.blobs.discard(&removed).await;
        Ok(())
    }

    pub async fn abort(&self, upload: Upload<'_>) -> Result<()> {
        let mut tx = self.db.begin();
        change(&mut tx, upload).await?;
        let removed = unname(&mut tx, upload, None).await?;
        sqlx::query("DELETE FROM open_uploads WHERE person = $1 AND name = $2")
            .bind(upload.person)
            .bind(upload.name)
            .execute(tx.conn().await?)
            .await?;
        tx.commit().await?;
        self.blobs.discard(&removed).await;
        Ok(())
    }

    pub async fn sweep(&self) -> Result<u64> {
        reservation::sweep(&self.db).await?;
        let stale: Vec<(i64, String)> =
            sqlx::query_as("SELECT person, name FROM open_uploads WHERE changed_at < $1")
                .bind(unix_now() - STALE_AFTER_SECONDS)
                .fetch_all(&mut *self.db.connection().await?)
                .await?;
        let mut removed = 0;
        for (person, name) in &stale {
            match self
                .abort(Upload {
                    person: *person,
                    name,
                })
                .await
            {
                Ok(()) => removed += 1,
                Err(Error::NotFound) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(removed)
    }
}

async fn change(tx: &mut Tx, upload: Upload<'_>) -> Result<()> {
    upload.check()?;
    let changed =
        sqlx::query("UPDATE open_uploads SET changed_at = $3 WHERE person = $1 AND name = $2")
            .bind(upload.person)
            .bind(upload.name)
            .bind(unix_now())
            .execute(tx.conn().await?)
            .await?;
    if changed.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

async fn unname(tx: &mut Tx, upload: Upload<'_>, chunk: Option<&str>) -> Result<Vec<String>> {
    let connection = tx.conn().await?;
    let pieces: Vec<String> = sqlx::query_scalar(
        "DELETE FROM upload_pieces
         WHERE person = $1 AND upload = $2 AND ($3::text IS NULL OR chunk = $3)
         RETURNING piece",
    )
    .bind(upload.person)
    .bind(upload.name)
    .bind(chunk)
    .fetch_all(&mut *connection)
    .await?;
    loosen(connection, &pieces).await?;
    Ok(pieces)
}
