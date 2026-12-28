use sqlx::PgConnection;

use super::{
    LiveRooms, MAX_BATCH_BYTES, MAX_BATCH_OPS, MAX_LOG_BYTES, MAX_LOG_OPS, MAX_SNAPSHOT_BYTES,
    Room, RoomEvent,
};
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

const KEEP_PREVIOUS_SECONDS: i64 = 24 * 3600;
const MAX_STORED_BYTES: i64 = 5 * 1024 * 1024 * 1024;
const MAX_BATCH_NAME: usize = 64;
const MAX_FORGOTTEN_AT_ONCE: i64 = 1000;

const ENSURE: &str = "INSERT INTO plugin_live_documents (tenant, plugin_id, kind, resource_id)
    SELECT $1, $2, $3, $4 WHERE NOT EXISTS (SELECT 1 FROM plugin_live_documents
        WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4)
    ON CONFLICT DO NOTHING";
const DOCUMENT: &str = "SELECT version, snapshot, snapshot_version, snapshot_by
    FROM plugin_live_documents
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4";
const LOCK: &str = "SELECT version, log_ops, log_bytes, bytes FROM plugin_live_documents
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4 FOR UPDATE";
const OPS: &str = "SELECT seq, person, batch, data FROM plugin_live_ops
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4 AND seq > $5
    ORDER BY seq";
const STORED_BATCH: &str = "SELECT max(seq) FROM plugin_live_ops
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND person = $5 AND batch = $6";
const INSERT_OPS: &str = "INSERT INTO plugin_live_ops
    (tenant, plugin_id, kind, resource_id, seq, person, batch, data)
    SELECT $1, $2, $3, $4, $5 + op.n, $6, $7, op.data
    FROM unnest($8::text[]) WITH ORDINALITY AS op(data, n)";
const STORED_BYTES: &str = "SELECT
    (SELECT coalesce(sum(size), 0) FROM plugin_blobs
     WHERE plugin_id = $2 AND tenant = $1 AND is_kept)::bigint
    + (SELECT coalesce(sum(bytes), 0) FROM plugin_live_documents
       WHERE tenant = $1 AND plugin_id = $2)::bigint";
const ADD: &str = "UPDATE plugin_live_documents SET version = $5,
    log_ops = log_ops + $6, log_bytes = log_bytes + $7,
    op_bytes = op_bytes + $7, bytes = bytes + $7
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4";
const SEED: &str = "UPDATE plugin_live_documents
    SET snapshot = $5, snapshot_by = $6, version = version + 1, snapshot_version = version + 1,
        bytes = bytes + octet_length($5)
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND snapshot IS NULL AND snapshot_version = version";
const SNAPSHOT: &str = "UPDATE plugin_live_documents SET
    previous = CASE WHEN previous_until > $8 THEN previous ELSE snapshot END,
    previous_version = CASE WHEN previous_until > $8 THEN previous_version ELSE snapshot_version END,
    previous_by = CASE WHEN previous_until > $8 THEN previous_by ELSE snapshot_by END,
    previous_until = CASE WHEN previous_until > $8 THEN previous_until ELSE $9 END,
    snapshot = $6, snapshot_version = $5, snapshot_by = $7
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND snapshot_version < $5 AND version >= $5";
const SETTLE: &str = "WITH gone AS (
        DELETE FROM plugin_live_ops o USING plugin_live_documents d
        WHERE d.tenant = $1 AND d.plugin_id = $2 AND d.kind = $3 AND d.resource_id = $4
          AND o.tenant = $1 AND o.plugin_id = $2 AND o.kind = $3 AND o.resource_id = $4
          AND o.seq <= coalesce(d.previous_version, d.snapshot_version)
        RETURNING octet_length(o.data) AS size
    ), freed AS (
        SELECT coalesce(sum(size), 0)::bigint AS bytes FROM gone
    ), log AS (
        SELECT count(o.seq) AS ops, coalesce(sum(octet_length(o.data)), 0)::bigint AS bytes
        FROM plugin_live_documents d
        LEFT JOIN plugin_live_ops o ON o.tenant = d.tenant AND o.plugin_id = d.plugin_id
            AND o.kind = d.kind AND o.resource_id = d.resource_id AND o.seq > d.snapshot_version
        WHERE d.tenant = $1 AND d.plugin_id = $2 AND d.kind = $3 AND d.resource_id = $4
    )
    UPDATE plugin_live_documents d SET
        log_ops = log.ops, log_bytes = log.bytes, op_bytes = d.op_bytes - freed.bytes,
        bytes = coalesce(octet_length(d.snapshot), 0) + coalesce(octet_length(d.previous), 0)
            + d.op_bytes - freed.bytes
    FROM freed, log
    WHERE d.tenant = $1 AND d.plugin_id = $2 AND d.kind = $3 AND d.resource_id = $4";
const REVERT: &str = "UPDATE plugin_live_documents SET
    snapshot = previous, snapshot_version = previous_version, snapshot_by = previous_by,
    previous = NULL, previous_version = NULL, previous_by = NULL, previous_until = NULL
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND previous_until > $5";
const OUTLIVED: &str = "SELECT tenant, plugin_id AS plugin, kind, resource_id AS id
    FROM plugin_live_documents WHERE previous_until <= $1 LIMIT $2";
const FORGET_PREVIOUS: &str = "UPDATE plugin_live_documents SET
    previous = NULL, previous_version = NULL, previous_by = NULL, previous_until = NULL
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND previous_until <= $5";
const CLEAR: &str = "UPDATE plugin_live_documents SET
    version = version + 1, snapshot_version = version + 1, snapshot = NULL, snapshot_by = NULL,
    previous = NULL, previous_version = NULL, previous_by = NULL, previous_until = NULL,
    log_ops = 0, log_bytes = 0, op_bytes = 0, bytes = 0
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4";
const DROP_OPS: &str = "DELETE FROM plugin_live_ops
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4";

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct LiveDocument {
    pub version: i64,
    pub snapshot: Option<String>,
    pub snapshot_version: i64,
    pub snapshot_by: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct LiveOp {
    pub seq: i64,
    pub person: i64,
    pub batch: String,
    pub data: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backlog {
    pub version: i64,
    pub snapshot: Option<(i64, Option<String>)>,
    pub ops: Vec<LiveOp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appended {
    Stored { version: i64 },
    Behind { version: i64 },
    SnapshotNeeded,
}

macro_rules! at {
    ($query:expr, $room:expr) => {
        $query
            .bind(&$room.tenant)
            .bind(&$room.plugin)
            .bind(&$room.kind)
            .bind(&$room.id)
    };
}

fn check_batch(batch: &str, ops: &[String]) -> Result<()> {
    if batch.is_empty() || batch.len() > MAX_BATCH_NAME {
        return Err(Error::invalid("batch", "invalid"));
    }
    if ops.is_empty() || ops.len() > MAX_BATCH_OPS {
        return Err(Error::invalid("ops", "1 to 100 operations"));
    }
    if ops.iter().map(String::len).sum::<usize>() > MAX_BATCH_BYTES {
        return Err(Error::invalid("ops", "too_large"));
    }
    Ok(())
}

const CHECK_EVERY_BYTES: i64 = 1024 * 1024;

#[derive(sqlx::FromRow)]
struct Held {
    version: i64,
    log_ops: i64,
    log_bytes: i64,
    bytes: i64,
}

async fn locked(tx: &mut PgConnection, room: &Room) -> Result<Held> {
    at!(sqlx::query(ENSURE), room).execute(&mut *tx).await?;
    Ok(at!(sqlx::query_as(LOCK), room).fetch_one(tx).await?)
}

fn crosses_a_step(before: i64, added: i64) -> bool {
    before / CHECK_EVERY_BYTES != before.saturating_add(added) / CHECK_EVERY_BYTES
}

async fn require_space(tx: &mut PgConnection, room: &Room, added: usize) -> Result<()> {
    let stored: i64 = sqlx::query_scalar(STORED_BYTES)
        .bind(&room.tenant)
        .bind(&room.plugin)
        .fetch_one(tx)
        .await?;
    let added = i64::try_from(added).unwrap_or(i64::MAX);
    if stored.saturating_add(added) > MAX_STORED_BYTES {
        return Err(Error::QuotaExceeded);
    }
    Ok(())
}

impl LiveRooms {
    pub async fn read(&self, room: &Room) -> Result<LiveDocument> {
        let found: Option<LiveDocument> = at!(sqlx::query_as(DOCUMENT), room)
            .fetch_optional(&self.db)
            .await?;
        Ok(found.unwrap_or_default())
    }

    pub async fn ops_after(&self, room: &Room, after: i64) -> Result<Vec<LiveOp>> {
        Ok(at!(sqlx::query_as(OPS), room)
            .bind(after)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn backlog(&self, room: &Room, after: Option<i64>) -> Result<Backlog> {
        let mut tx = self.db.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *tx)
            .await?;
        let found: Option<LiveDocument> = at!(sqlx::query_as(DOCUMENT), room)
            .fetch_optional(&mut *tx)
            .await?;
        let document = found.unwrap_or_default();
        let from =
            after.filter(|after| (document.snapshot_version..=document.version).contains(after));
        let ops = at!(sqlx::query_as(OPS), room)
            .bind(from.unwrap_or(document.snapshot_version))
            .fetch_all(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Backlog {
            version: document.version,
            snapshot: from
                .is_none()
                .then_some((document.snapshot_version, document.snapshot)),
            ops,
        })
    }

    pub async fn append(
        &self,
        room: &Room,
        person: i64,
        batch: &str,
        after: i64,
        ops: &[String],
    ) -> Result<Appended> {
        check_batch(batch, ops)?;
        let mut tx = self.db.begin().await?;
        let held = locked(&mut tx, room).await?;
        let stored: Option<i64> = at!(sqlx::query_scalar(STORED_BATCH), room)
            .bind(person)
            .bind(batch)
            .fetch_one(&mut *tx)
            .await?;
        if let Some(version) = stored {
            return Ok(Appended::Stored { version });
        }
        if after != held.version {
            return Ok(Appended::Behind {
                version: held.version,
            });
        }
        let added: usize = ops.iter().map(String::len).sum();
        let bytes = i64::try_from(added).unwrap_or(i64::MAX);
        let log_bytes = held.log_bytes.saturating_add(bytes);
        if held.log_ops >= MAX_LOG_OPS || log_bytes > MAX_LOG_BYTES {
            return Ok(Appended::SnapshotNeeded);
        }
        if crosses_a_step(held.bytes, bytes) {
            require_space(&mut tx, room, added).await?;
        }
        at!(sqlx::query(INSERT_OPS), room)
            .bind(held.version)
            .bind(person)
            .bind(batch)
            .bind(ops)
            .execute(&mut *tx)
            .await?;
        let count = i64::try_from(ops.len()).unwrap_or(0);
        let version = held.version + count;
        at!(sqlx::query(ADD), room)
            .bind(version)
            .bind(count)
            .bind(bytes)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.announce(room, RoomEvent::Ops { version }).await?;
        Ok(Appended::Stored { version })
    }

    pub async fn seed(&self, room: &Room, person: i64, data: &str) -> Result<bool> {
        if data.len() > MAX_SNAPSHOT_BYTES {
            return Err(Error::invalid("snapshot", "too_large"));
        }
        let mut tx = self.db.begin().await?;
        locked(&mut tx, room).await?;
        require_space(&mut tx, room, data.len()).await?;
        let done = at!(sqlx::query(SEED), room)
            .bind(data)
            .bind(person)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        let seeded = done.rows_affected() == 1;
        if seeded {
            self.announce(room, RoomEvent::Seeded).await?;
        }
        Ok(seeded)
    }

    pub async fn snapshot(
        &self,
        room: &Room,
        person: i64,
        version: i64,
        data: &str,
    ) -> Result<bool> {
        if data.len() > MAX_SNAPSHOT_BYTES {
            return Err(Error::invalid("snapshot", "too_large"));
        }
        let mut tx = self.db.begin().await?;
        locked(&mut tx, room).await?;
        require_space(&mut tx, room, data.len()).await?;
        let now = unix_now();
        let done = at!(sqlx::query(SNAPSHOT), room)
            .bind(version)
            .bind(data)
            .bind(person)
            .bind(now)
            .bind(now + KEEP_PREVIOUS_SECONDS)
            .execute(&mut *tx)
            .await?;
        if done.rows_affected() == 0 {
            return Ok(false);
        }
        at!(sqlx::query(SETTLE), room).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(true)
    }

    pub async fn revert(&self, room: &Room) -> Result<bool> {
        let mut tx = self.db.begin().await?;
        let done = at!(sqlx::query(REVERT), room)
            .bind(unix_now())
            .execute(&mut *tx)
            .await?;
        if done.rows_affected() != 1 {
            return Ok(false);
        }
        at!(sqlx::query(SETTLE), room).execute(&mut *tx).await?;
        tx.commit().await?;
        self.announce(room, RoomEvent::Reverted).await?;
        Ok(true)
    }

    pub async fn forget_outlived(&self, now: i64) -> Result<u64> {
        let outlived: Vec<Room> = sqlx::query_as(OUTLIVED)
            .bind(now)
            .bind(MAX_FORGOTTEN_AT_ONCE)
            .fetch_all(&self.db)
            .await?;
        let mut forgotten = 0;
        for room in outlived {
            let mut tx = self.db.begin().await?;
            let done = at!(sqlx::query(FORGET_PREVIOUS), room)
                .bind(now)
                .execute(&mut *tx)
                .await?;
            if done.rows_affected() == 1 {
                at!(sqlx::query(SETTLE), room).execute(&mut *tx).await?;
                forgotten += 1;
            }
            tx.commit().await?;
        }
        Ok(forgotten)
    }

    pub async fn clear(&self, room: &Room) -> Result<()> {
        let mut tx = self.db.begin().await?;
        at!(sqlx::query(DROP_OPS), room).execute(&mut *tx).await?;
        at!(sqlx::query(CLEAR), room).execute(&mut *tx).await?;
        tx.commit().await?;
        self.announce(room, RoomEvent::Reverted).await
    }
}
