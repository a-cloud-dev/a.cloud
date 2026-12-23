use super::Mail;
use crate::Result;
use crate::secret::unix_now;

const CLAIM: &str = include_str!("../../sql/port/mail_outbox_claim.sql");
const FINISH: &str = "UPDATE mail_outbox SET state = $2, error = $3, refused = $4, queue_id = $5,
    stored = NULL, delivered = NULL, claimed_until = 0 WHERE id = $1";
const FORGET: &str = "DELETE FROM mail_outbox
    WHERE state IN ('sent', 'failed') AND send_at < $1";
const CLAIM_SECONDS: i64 = 300;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Due {
    pub id: i64,
    pub user_id: i64,
    pub draft_message: Option<i64>,
    pub envelope_from: String,
    pub recipients: Vec<String>,
    pub message_id: String,
    pub stored: Vec<u8>,
    pub delivered: Vec<u8>,
    pub attempts: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Posted {
    pub error: String,
    pub refused: Vec<String>,
    pub queue_id: Option<i64>,
}

impl Mail {
    pub async fn claim_outbox(&self, limit: i64) -> Result<Vec<Due>> {
        let now = unix_now();
        Ok(sqlx::query_as(CLAIM)
            .bind(now)
            .bind(now + CLAIM_SECONDS)
            .bind(limit)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn finish_outbox(&self, id: i64, posted: &Posted) -> Result<()> {
        let state = if posted.error.is_empty() {
            "sent"
        } else {
            "failed"
        };
        sqlx::query(FINISH)
            .bind(id)
            .bind(state)
            .bind(&posted.error)
            .bind(&posted.refused)
            .bind(posted.queue_id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn forget_outbox(&self, before: i64) -> Result<u64> {
        Ok(sqlx::query(FORGET)
            .bind(before)
            .execute(&self.db)
            .await?
            .rows_affected())
    }

    pub async fn drop_draft(&self, user_id: i64, message_id: i64) -> Result<()> {
        let drafts = self.mailbox_by_role(user_id, super::Role::Drafts).await?.id;
        let uids: Vec<i64> = sqlx::query_scalar(
            "SELECT uid FROM mail_mailbox_messages WHERE mailbox_id = $1 AND message_id = $2",
        )
        .bind(drafts)
        .bind(message_id)
        .fetch_all(&self.db)
        .await?;
        if !uids.is_empty() {
            self.remove_messages(user_id, drafts, &uids).await?;
        }
        Ok(())
    }
}
