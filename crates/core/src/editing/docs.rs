use sqlx::Row;
use sqlx::postgres::PgRow;

use super::{Editing, hub};
use crate::secret::unix_now;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocState {
    pub file_id: i64,
    pub epoch: i64,
    pub head: i64,
    pub base_seq: i64,
    pub base_etag: String,
    pub last_op_at: i64,
    pub last_op_connection: Option<String>,
    pub log_bytes: i64,
}

impl DocState {
    pub(super) fn from_row(row: &PgRow) -> Result<Self> {
        Ok(Self {
            file_id: row.try_get("file_id")?,
            epoch: row.try_get("epoch")?,
            head: row.try_get("head")?,
            base_seq: row.try_get("base_seq")?,
            base_etag: row.try_get("base_etag")?,
            last_op_at: row.try_get("last_op_at")?,
            last_op_connection: row.try_get("last_op_connection")?,
            log_bytes: row.try_get("log_bytes")?,
        })
    }
}

pub(super) const COLUMNS: &str =
    "file_id, epoch, head, base_seq, base_etag, last_op_at, last_op_connection, log_bytes";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checkpointing {
    pub epoch: i64,
    pub up_to_seq: i64,
}

impl Editing {
    pub async fn sync(&self, file_id: i64, etag: &str) -> Result<DocState> {
        let now = unix_now();
        let mut tx = self.db.begin().await?;
        sqlx::query(
            "INSERT INTO editing_docs (file_id, base_etag, updated_at) VALUES ($1, $2, $3)
             ON CONFLICT (file_id) DO NOTHING",
        )
        .bind(file_id)
        .bind(etag)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        let row = sqlx::query(&format!(
            "SELECT {COLUMNS}, checkpointing_until FROM editing_docs WHERE file_id = $1 FOR UPDATE"
        ))
        .bind(file_id)
        .fetch_one(&mut *tx)
        .await?;
        let mut state = DocState::from_row(&row)?;
        let checkpointing_until: i64 = row.try_get("checkpointing_until")?;
        if state.base_etag != etag && checkpointing_until < now {
            let row = sqlx::query(&format!(
                "UPDATE editing_docs SET epoch = epoch + 1, head = 0, base_seq = 0, base_etag = $2,
                     last_op_at = 0, last_op_connection = NULL, log_bytes = 0, updated_at = $3
                 WHERE file_id = $1 RETURNING {COLUMNS}"
            ))
            .bind(file_id)
            .bind(etag)
            .bind(now)
            .fetch_one(&mut *tx)
            .await?;
            state = DocState::from_row(&row)?;
            sqlx::query("DELETE FROM editing_ops WHERE file_id = $1 AND epoch < $2")
                .bind(file_id)
                .bind(state.epoch)
                .execute(&mut *tx)
                .await?;
            hub::notify(&mut tx, &format!("r:{file_id}:{}", state.epoch)).await?;
        }
        tx.commit().await?;
        Ok(state)
    }

    pub async fn adopt(&self, file_id: i64, etag: &str) -> Result<Option<DocState>> {
        let now = unix_now();
        let mut tx = self.db.begin().await?;
        let Some(row) = sqlx::query(&format!(
            "SELECT {COLUMNS} FROM editing_docs WHERE file_id = $1 FOR UPDATE"
        ))
        .bind(file_id)
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(None);
        };
        let mut state = DocState::from_row(&row)?;
        if state.base_etag != etag {
            let row = sqlx::query(&format!(
                "UPDATE editing_docs SET epoch = epoch + 1, head = 0, base_seq = 0, base_etag = $2,
                     last_op_at = 0, last_op_connection = NULL, log_bytes = 0,
                     checkpointing_until = 0, updated_at = $3
                 WHERE file_id = $1 RETURNING {COLUMNS}"
            ))
            .bind(file_id)
            .bind(etag)
            .bind(now)
            .fetch_one(&mut *tx)
            .await?;
            state = DocState::from_row(&row)?;
            sqlx::query("DELETE FROM editing_ops WHERE file_id = $1 AND epoch < $2")
                .bind(file_id)
                .bind(state.epoch)
                .execute(&mut *tx)
                .await?;
            hub::notify(&mut tx, &format!("r:{file_id}:{}", state.epoch)).await?;
        }
        tx.commit().await?;
        Ok(Some(state))
    }

    pub async fn state(&self, file_id: i64) -> Result<Option<DocState>> {
        let row = sqlx::query(&format!(
            "SELECT {COLUMNS} FROM editing_docs WHERE file_id = $1"
        ))
        .bind(file_id)
        .fetch_optional(&self.db)
        .await?;
        row.as_ref().map(DocState::from_row).transpose()
    }

    pub fn snapshot_due(&self, state: &DocState) -> Option<i64> {
        let pending = state.head - state.base_seq;
        if pending <= 0 {
            return None;
        }
        let idle = unix_now() - state.last_op_at >= self.limits.snapshot_idle_seconds;
        (pending >= self.limits.snapshot_every_ops || idle).then_some(state.head)
    }

    pub async fn begin_checkpoint(
        &self,
        file_id: i64,
        epoch: i64,
        up_to_seq: i64,
        revision: &str,
    ) -> Result<Checkpointing> {
        let state = self.state(file_id).await?.ok_or(Error::NotFound)?;
        if state.epoch != epoch || state.base_etag != revision {
            return Err(Error::Changed);
        }
        if up_to_seq < state.base_seq || up_to_seq > state.head {
            return Err(Error::invalid("upToSeq", "out_of_range"));
        }
        let claimed = sqlx::query(
            "UPDATE editing_docs SET checkpointing_until = $2
             WHERE file_id = $1 AND epoch = $3 AND checkpointing_until < $4",
        )
        .bind(file_id)
        .bind(unix_now() + self.limits.checkpoint_window_seconds)
        .bind(epoch)
        .bind(unix_now())
        .execute(&self.db)
        .await?
        .rows_affected();
        if claimed == 0 {
            return Err(Error::Locked);
        }
        Ok(Checkpointing { epoch, up_to_seq })
    }

    pub async fn abort_checkpoint(&self, file_id: i64) -> Result<()> {
        sqlx::query("UPDATE editing_docs SET checkpointing_until = 0 WHERE file_id = $1")
            .bind(file_id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn attach_checkpoint(
        &self,
        file_id: i64,
        checkpoint: Checkpointing,
        new_etag: &str,
    ) -> Result<()> {
        let cutoff = unix_now() - self.limits.retention_seconds;
        let mut tx = self.db.begin().await?;
        let moved = sqlx::query(
            "UPDATE editing_docs SET base_seq = $3, base_etag = $4, checkpointing_until = 0,
                 updated_at = $5
             WHERE file_id = $1 AND epoch = $2",
        )
        .bind(file_id)
        .bind(checkpoint.epoch)
        .bind(checkpoint.up_to_seq)
        .bind(new_etag)
        .bind(unix_now())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if moved == 0 {
            return Err(Error::Changed);
        }
        sqlx::query(
            "DELETE FROM editing_ops WHERE file_id = $1 AND epoch = $2 AND seq <= $3 AND created_at < $4",
        )
        .bind(file_id)
        .bind(checkpoint.epoch)
        .bind(checkpoint.up_to_seq)
        .bind(cutoff)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE editing_docs SET log_bytes = COALESCE(
                 (SELECT SUM(bytes) FROM editing_ops WHERE file_id = $1 AND epoch = $2 AND seq > $3), 0)
             WHERE file_id = $1",
        )
        .bind(file_id)
        .bind(checkpoint.epoch)
        .bind(checkpoint.up_to_seq)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn sweep_ops(&self) -> Result<u64> {
        let cutoff = unix_now() - self.limits.retention_seconds;
        Ok(sqlx::query(
            "DELETE FROM editing_ops WHERE ctid IN (
               SELECT o.ctid FROM editing_ops o JOIN editing_docs d
                 ON o.file_id = d.file_id AND o.epoch = d.epoch AND o.seq <= d.base_seq
               WHERE o.created_at < $1
               LIMIT $2)",
        )
        .bind(cutoff)
        .bind(crate::batches::BATCH)
        .execute(&self.db)
        .await?
        .rows_affected())
    }

    pub async fn sweep(&self) -> Result<u64> {
        let ops = crate::batches::drain(|| self.sweep_ops()).await?;
        sqlx::query("DELETE FROM editing_presence WHERE seen_at < $1")
            .bind(unix_now() - self.limits.presence_expiry_seconds * 4)
            .execute(&self.db)
            .await?;
        Ok(ops)
    }
}
