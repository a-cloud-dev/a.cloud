use sqlx::PgConnection;

use super::Mail;
use super::queue::{ITEM_COLUMNS, QueueItem, RecipientState};
use crate::secret::unix_now;
use crate::{Error, Result};

const MAX_ERROR_CHARS: usize = 1000;

fn clip(error: &str) -> String {
    super::summary::clean(error, MAX_ERROR_CHARS)
}

async fn settle(conn: &mut PgConnection, queue_id: i64, error: &str) -> Result<bool> {
    let open: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM mail_queue_recipients WHERE queue_id = $1 AND status IN ('pending', 'deferred')",
    )
    .bind(queue_id)
    .fetch_one(&mut *conn)
    .await?;
    let is_finished = open == 0;
    sqlx::query(
        "UPDATE mail_queue SET last_error = CASE WHEN $2 = '' THEN last_error ELSE $2 END, \
           finished_at = CASE WHEN $3 THEN COALESCE(finished_at, $4) ELSE finished_at END WHERE id = $1",
    )
    .bind(queue_id)
    .bind(error)
    .bind(is_finished)
    .bind(unix_now())
    .execute(conn)
    .await?;
    Ok(is_finished)
}

impl Mail {
    async fn record(
        &self,
        queue_id: i64,
        address: &str,
        state: RecipientState,
        error: &str,
    ) -> Result<bool> {
        let error = clip(error);
        let mut tx = self.db.begin().await?;
        sqlx::query("SELECT id FROM mail_queue WHERE id = $1 FOR UPDATE")
            .bind(queue_id)
            .fetch_one(&mut *tx)
            .await?;
        let done = sqlx::query(
            "UPDATE mail_queue_recipients SET status = $3, attempts = attempts + 1, last_error = $4, updated_at = $5 \
             WHERE queue_id = $1 AND address = $2 AND status IN ('pending', 'deferred')",
        )
        .bind(queue_id)
        .bind(address)
        .bind(state.as_str())
        .bind(&error)
        .bind(unix_now())
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        let is_finished = settle(&mut tx, queue_id, &error).await?;
        tx.commit().await?;
        Ok(is_finished)
    }

    pub async fn mark_delivered(&self, queue_id: i64, address: &str) -> Result<bool> {
        self.record(queue_id, address, RecipientState::Delivered, "")
            .await
    }

    pub async fn mark_temp_failure(
        &self,
        queue_id: i64,
        address: &str,
        error: &str,
    ) -> Result<bool> {
        self.record(queue_id, address, RecipientState::Deferred, error)
            .await
    }

    pub async fn mark_permanent_failure(
        &self,
        queue_id: i64,
        address: &str,
        error: &str,
    ) -> Result<bool> {
        self.record(queue_id, address, RecipientState::Failed, error)
            .await
    }

    pub async fn expire_overdue(&self) -> Result<u64> {
        let now = unix_now();
        let mut tx = self.db.begin().await?;
        let ids: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM mail_queue WHERE finished_at IS NULL AND expires_at <= $1 \
             ORDER BY id LIMIT 1000 FOR UPDATE SKIP LOCKED",
        )
        .bind(now)
        .fetch_all(&mut *tx)
        .await?;
        if ids.is_empty() {
            return Ok(0);
        }
        sqlx::query(
            "UPDATE mail_queue_recipients SET status = 'failed', \
               last_error = CASE WHEN last_error = '' THEN 'expired in the queue' ELSE last_error END, updated_at = $2 \
             WHERE queue_id = ANY($1) AND status IN ('pending', 'deferred')",
        )
        .bind(&ids)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE mail_queue SET finished_at = $2 WHERE id = ANY($1)")
            .bind(&ids)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(u64::try_from(ids.len()).unwrap_or(0))
    }

    pub async fn claim_dsn_due(&self, limit: i64) -> Result<Vec<QueueItem>> {
        let mut items: Vec<QueueItem> = sqlx::query_as(&format!(
            "UPDATE mail_queue SET dsn_sent_at = $1 WHERE id IN ( \
               SELECT q.id FROM mail_queue q WHERE q.finished_at IS NOT NULL AND q.dsn_needed \
                 AND q.dsn_sent_at IS NULL \
                 AND EXISTS (SELECT 1 FROM mail_queue_recipients r WHERE r.queue_id = q.id AND r.status = 'failed') \
               ORDER BY q.id LIMIT $2 FOR UPDATE SKIP LOCKED) RETURNING {ITEM_COLUMNS}"
        ))
        .bind(unix_now())
        .bind(limit.clamp(1, 1000))
        .fetch_all(&self.db)
        .await?;
        let ids: Vec<i64> = items.iter().map(|item| item.id).collect();
        let recipients = self.queue_recipients(&ids).await?;
        for item in &mut items {
            item.recipients = recipients
                .iter()
                .filter(|r| r.queue_id == item.id)
                .cloned()
                .collect();
        }
        Ok(items)
    }

    pub async fn release_dsn(&self, queue_id: i64) -> Result<()> {
        sqlx::query("UPDATE mail_queue SET dsn_sent_at = NULL WHERE id = $1")
            .bind(queue_id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn purge_finished(&self, older_than: i64) -> Result<u64> {
        crate::batches::drain(|| self.purge_finished_batch(older_than)).await
    }

    async fn purge_finished_batch(&self, older_than: i64) -> Result<u64> {
        let done = sqlx::query(
            "DELETE FROM mail_queue WHERE id IN ( \
               SELECT q.id FROM mail_queue q WHERE q.finished_at IS NOT NULL AND q.finished_at < $1 \
                 AND (NOT q.dsn_needed OR q.dsn_sent_at IS NOT NULL \
                      OR NOT EXISTS (SELECT 1 FROM mail_queue_recipients r WHERE r.queue_id = q.id AND r.status = 'failed')) \
               ORDER BY q.id LIMIT $2 FOR UPDATE SKIP LOCKED)",
        )
        .bind(older_than)
        .bind(crate::batches::BATCH)
        .execute(&self.db)
        .await?;
        Ok(done.rows_affected())
    }
}
