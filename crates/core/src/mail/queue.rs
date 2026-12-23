use bytes::Bytes;

use super::Mail;
use super::address::parse_address;
use crate::secret::unix_now;
use crate::{Error, Result};

pub const QUEUE_LIFETIME_SECONDS: i64 = 5 * 86_400;
pub const DSN_RETENTION_SECONDS: i64 = 7 * 86_400;
pub const MAX_QUEUE_RECIPIENTS: usize = 1000;
const MAX_CLAIM: i64 = 1000;
const BACKOFF_SECONDS: [i64; 8] = [300, 900, 1800, 3600, 7200, 14_400, 28_800, 43_200];

#[derive(Clone, Debug)]
pub struct NewQueued {
    pub user_id: Option<i64>,
    pub envelope_from: String,
    pub recipients: Vec<String>,
    pub raw: Bytes,
    pub dsn_needed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipientState {
    Pending,
    Delivered,
    Deferred,
    Failed,
}

impl RecipientState {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Delivered => "delivered",
            Self::Deferred => "deferred",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct QueueRecipient {
    pub queue_id: i64,
    pub address: String,
    pub status: String,
    pub attempts: i32,
    pub last_error: String,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct QueueItem {
    pub id: i64,
    pub user_id: Option<i64>,
    pub blob: String,
    pub size: i64,
    pub envelope_from: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub next_attempt_at: i64,
    pub attempts: i32,
    pub last_error: String,
    pub dsn_needed: bool,
    pub dsn_sent_at: Option<i64>,
    pub finished_at: Option<i64>,
    #[sqlx(skip)]
    pub recipients: Vec<QueueRecipient>,
}

pub(crate) const ITEM_COLUMNS: &str = "id, user_id, blob, size, envelope_from, created_at, expires_at, \
     next_attempt_at, attempts, last_error, dsn_needed, dsn_sent_at, finished_at";

pub(crate) fn backoff(attempts: i32) -> i64 {
    let index = usize::try_from(attempts.max(1) - 1).unwrap_or(0);
    BACKOFF_SECONDS[index.min(BACKOFF_SECONDS.len() - 1)]
}

impl Mail {
    pub async fn enqueue(&self, new: NewQueued) -> Result<i64> {
        self.enqueue_once(None, new).await
    }

    pub async fn enqueue_once(&self, outbox: Option<i64>, new: NewQueued) -> Result<i64> {
        if new.recipients.is_empty() || new.recipients.len() > MAX_QUEUE_RECIPIENTS {
            return Err(Error::invalid("recipients", "use 1 to 1000 recipients"));
        }
        let from = if new.envelope_from.is_empty() {
            String::new()
        } else {
            parse_address(&new.envelope_from)?.canonical()
        };
        let mut recipients = Vec::with_capacity(new.recipients.len());
        for address in &new.recipients {
            let canonical = parse_address(address)?.canonical();
            if !recipients.contains(&canonical) {
                recipients.push(canonical);
            }
        }
        let blob = self.store_raw(&new.raw).await?;
        let now = unix_now();
        let mut tx = self.db.begin().await?;
        let inserted: Option<i64> = sqlx::query_scalar(
            "INSERT INTO mail_queue (user_id, blob, size, envelope_from, created_at, expires_at, \
               next_attempt_at, dsn_needed, outbox_id) VALUES ($1, $2, $3, $4, $5, $6, $5, $7, $8) \
             ON CONFLICT (outbox_id) WHERE outbox_id IS NOT NULL DO NOTHING RETURNING id",
        )
        .bind(new.user_id)
        .bind(&blob.hash)
        .bind(blob.size)
        .bind(&from)
        .bind(now)
        .bind(now + QUEUE_LIFETIME_SECONDS)
        .bind(new.dsn_needed)
        .bind(outbox)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(id) = inserted else {
            let queued = sqlx::query_scalar("SELECT id FROM mail_queue WHERE outbox_id = $1")
                .bind(outbox)
                .fetch_one(&mut *tx)
                .await?;
            return Ok(queued);
        };
        sqlx::query(
            "INSERT INTO mail_queue_recipients (queue_id, address, updated_at) \
             SELECT $1, a, $3 FROM unnest($2::text[]) a",
        )
        .bind(id)
        .bind(&recipients)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    pub async fn queue_item(&self, id: i64) -> Result<QueueItem> {
        let mut item: QueueItem = sqlx::query_as(&format!(
            "SELECT {ITEM_COLUMNS} FROM mail_queue WHERE id = $1"
        ))
        .bind(id)
        .fetch_one(&self.db)
        .await?;
        item.recipients = self.queue_recipients(&[id]).await?;
        Ok(item)
    }

    pub(crate) async fn queue_recipients(&self, ids: &[i64]) -> Result<Vec<QueueRecipient>> {
        Ok(sqlx::query_as(
            "SELECT queue_id, address, status, attempts, last_error FROM mail_queue_recipients \
             WHERE queue_id = ANY($1) ORDER BY queue_id, address",
        )
        .bind(ids)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn claim_due(&self, limit: i64) -> Result<Vec<QueueItem>> {
        self.expire_overdue().await?;
        let now = unix_now();
        let mut tx = self.db.begin().await?;
        let due: Vec<(i64, i32, i64)> = sqlx::query_as(
            "SELECT id, attempts, expires_at FROM mail_queue \
             WHERE finished_at IS NULL AND next_attempt_at <= $1 \
             ORDER BY next_attempt_at, id LIMIT $2 FOR UPDATE SKIP LOCKED",
        )
        .bind(now)
        .bind(limit.clamp(1, MAX_CLAIM))
        .fetch_all(&mut *tx)
        .await?;
        let mut items = Vec::with_capacity(due.len());
        for (id, attempts, expires_at) in due {
            let next = (now + backoff(attempts + 1)).min(expires_at);
            let item: QueueItem = sqlx::query_as(&format!(
                "UPDATE mail_queue SET attempts = attempts + 1, next_attempt_at = $2 WHERE id = $1 \
                 RETURNING {ITEM_COLUMNS}"
            ))
            .bind(id)
            .bind(next)
            .fetch_one(&mut *tx)
            .await?;
            items.push(item);
        }
        tx.commit().await?;
        let ids: Vec<i64> = items.iter().map(|item| item.id).collect();
        let mut recipients = self.queue_recipients(&ids).await?;
        for item in &mut items {
            item.recipients = recipients
                .iter()
                .filter(|r| {
                    r.queue_id == item.id && matches!(r.status.as_str(), "pending" | "deferred")
                })
                .cloned()
                .collect();
        }
        recipients.clear();
        Ok(items)
    }
}
