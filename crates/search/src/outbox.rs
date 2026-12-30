use acloud_base::{Result, Tx};
use sqlx::{FromRow, PgConnection};

use crate::index::columns;
use crate::{Kind, Ref};

pub const MAX_ATTEMPTS: i32 = 10;
pub const STALE_CLAIM_SECONDS: i64 = 300;
const BACKOFF_SECONDS: i64 = 5;
const TEXT_DELAY_SECONDS: i32 = 2;

const TOUCH: &str = "SELECT search_touch(u.kind, u.id, $3::smallint, $4::smallint, $5)
    FROM unnest($1::smallint[], $2::bigint[]) AS u(kind, id)";
const CLAIM: &str = "WITH picked AS (
        SELECT id FROM search_outbox
        WHERE claimed_by IS NULL AND lane = $2 AND run_after <= extract(epoch FROM now()) AND attempts < $4
        ORDER BY run_after, id LIMIT $3 FOR UPDATE SKIP LOCKED
    )
    UPDATE search_outbox o SET claimed_by = $1, claimed_at = extract(epoch FROM now())::bigint
    FROM picked WHERE o.id = picked.id
    RETURNING o.id, o.kind, o.ref_id, o.op, o.lane, o.claimed_by";
const COMPLETE: &str = "DELETE FROM search_outbox WHERE id = $1 AND claimed_by = $2";
const HAS_TWIN: &str = "SELECT EXISTS (SELECT 1 FROM search_outbox t JOIN search_outbox o
        ON o.kind = t.kind AND o.ref_id = t.ref_id AND o.lane = t.lane
        WHERE o.id = $1 AND o.claimed_by = $2 AND t.claimed_by IS NULL)";
const RETRY: &str = "UPDATE search_outbox SET claimed_by = NULL, claimed_at = NULL,
        attempts = attempts + 1, last_error = left($2, 500),
        run_after = extract(epoch FROM now())::bigint + $3 * (attempts + 1) * (attempts + 1)
    WHERE id = $1 AND claimed_by = $4";
const DROP_STALE_TWINS: &str = "DELETE FROM search_outbox o
    WHERE o.claimed_by IS NOT NULL AND o.claimed_at < extract(epoch FROM now()) - $1
      AND EXISTS (SELECT 1 FROM search_outbox t WHERE t.kind = o.kind AND t.ref_id = o.ref_id
                  AND t.lane = o.lane AND t.claimed_by IS NULL)";
const RELEASE_STALE: &str = "UPDATE search_outbox
    SET claimed_by = NULL, claimed_at = NULL, attempts = attempts + 1
    WHERE claimed_by IS NOT NULL AND claimed_at < extract(epoch FROM now()) - $1";
const RELEASE: &str = "UPDATE search_outbox SET claimed_at = 0 WHERE claimed_by = ANY($1)";
const BACKLOG: &str =
    "SELECT count(*) FILTER (WHERE claimed_by IS NULL AND attempts < $1) AS pending,
        count(*) FILTER (WHERE claimed_by IS NOT NULL) AS claimed,
        count(*) FILTER (WHERE claimed_by IS NULL AND attempts >= $1) AS dead
    FROM search_outbox";

const GIVEN_UP: &str = "SELECT COALESCE(last_error, '') AS reason, count(*) AS count
    FROM search_outbox WHERE claimed_by IS NULL AND attempts >= $1
    GROUP BY 1 ORDER BY 2 DESC, 1 LIMIT 20";
const TRY_AGAIN: &str = "UPDATE search_outbox SET attempts = 0, last_error = NULL, run_after = 0
    WHERE claimed_by IS NULL AND attempts >= $1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Upsert = 1,
    Delete = 2,
    Subtree = 3,
}

impl Op {
    const fn from_code(code: i16) -> Self {
        match code {
            2 => Self::Delete,
            3 => Self::Subtree,
            _ => Self::Upsert,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Fast = 0,
    Slow = 1,
}

#[derive(Clone, Debug, FromRow)]
pub struct Job {
    pub id: i64,
    pub kind: i16,
    pub ref_id: i64,
    pub op: i16,
    pub lane: i16,
    pub claimed_by: String,
}

impl Job {
    pub fn of(&self) -> Option<Ref> {
        let kind = Kind::from_code(self.kind)?;
        Some(Ref {
            kind,
            id: self.ref_id,
        })
    }

    pub const fn op(&self) -> Op {
        Op::from_code(self.op)
    }

    pub const fn is_slow(&self) -> bool {
        self.lane == Lane::Slow as i16
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, FromRow)]
pub struct Backlog {
    pub pending: i64,
    pub claimed: i64,
    pub dead: i64,
}

pub async fn release(c: &mut PgConnection, gone: &[String]) -> Result<u64> {
    let released = sqlx::query(RELEASE).bind(gone).execute(c).await?;
    Ok(released.rows_affected())
}

pub async fn touch(tx: &mut Tx, refs: &[Ref], op: Op) -> Result<()> {
    queue(tx, refs, (op, Lane::Fast, 0)).await
}

pub async fn queue_text(tx: &mut Tx, of: Ref) -> Result<()> {
    queue(tx, &[of], (Op::Upsert, Lane::Slow, TEXT_DELAY_SECONDS)).await
}

async fn queue(tx: &mut Tx, refs: &[Ref], (op, lane, delay): (Op, Lane, i32)) -> Result<()> {
    let (kinds, ids) = columns(refs);
    sqlx::query(TOUCH)
        .bind(kinds)
        .bind(ids)
        .bind(op as i16)
        .bind(lane as i16)
        .bind(delay)
        .execute(tx.conn().await?)
        .await?;
    Ok(())
}

pub async fn backlog(c: &mut PgConnection) -> Result<Backlog> {
    Ok(sqlx::query_as(BACKLOG)
        .bind(MAX_ATTEMPTS)
        .fetch_one(c)
        .await?)
}

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct GivenUp {
    pub reason: String,
    pub count: i64,
}

pub async fn given_up(c: &mut PgConnection) -> Result<Vec<GivenUp>> {
    Ok(sqlx::query_as(GIVEN_UP)
        .bind(MAX_ATTEMPTS)
        .fetch_all(c)
        .await?)
}

pub async fn try_again(c: &mut PgConnection) -> Result<u64> {
    let tried = sqlx::query(TRY_AGAIN).bind(MAX_ATTEMPTS).execute(c).await?;
    Ok(tried.rows_affected())
}

pub async fn claim(c: &mut PgConnection, worker: &str, lane: Lane, limit: i64) -> Result<Vec<Job>> {
    for statement in [DROP_STALE_TWINS, RELEASE_STALE] {
        sqlx::query(statement)
            .bind(STALE_CLAIM_SECONDS)
            .execute(&mut *c)
            .await?;
    }
    Ok(sqlx::query_as(CLAIM)
        .bind(worker)
        .bind(lane as i16)
        .bind(limit)
        .bind(MAX_ATTEMPTS)
        .fetch_all(c)
        .await?)
}

pub async fn complete(c: &mut PgConnection, job: &Job) -> Result<()> {
    sqlx::query(COMPLETE)
        .bind(job.id)
        .bind(&job.claimed_by)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn fail(tx: &mut Tx, job: &Job, error: &str) -> Result<()> {
    let c = tx.conn().await?;
    let has_twin: bool = sqlx::query_scalar(HAS_TWIN)
        .bind(job.id)
        .bind(&job.claimed_by)
        .fetch_one(&mut *c)
        .await?;
    if has_twin {
        return complete(c, job).await;
    }
    sqlx::query(RETRY)
        .bind(job.id)
        .bind(error)
        .bind(BACKOFF_SECONDS)
        .bind(&job.claimed_by)
        .execute(c)
        .await?;
    Ok(())
}
