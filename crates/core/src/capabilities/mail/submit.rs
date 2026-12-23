use super::drafts::{MailDraft, check_key};
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation, number, numbers};
use crate::capabilities::CallBlobs;
use crate::secret::unix_now;

const EARLIER: &str = "SELECT id FROM mail_outbox WHERE user_id = $1 AND key = $2";
const WAITING: &str = "SELECT count(*) FROM mail_outbox
    WHERE user_id = $1 AND state IN ('waiting', 'sending')";
const INSERT: &str = "INSERT INTO mail_outbox (user_id, key, draft_message, envelope_from,
        recipients, message_id, subject, stored, delivered, send_at, created_at)
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
    ON CONFLICT (user_id, key) DO NOTHING";
const CANCEL: &str = "DELETE FROM mail_outbox WHERE user_id = $1 AND id = $2 AND state = 'waiting'";
const EXISTS: &str = "SELECT EXISTS (SELECT 1 FROM mail_outbox WHERE user_id = $1 AND id = $2)";
const SUBMITTED: &str = include_str!("../../../sql/port/mail_submissions.sql");

const MAX_WAITING: i64 = 100;
const MAX_ASKED: usize = 50;
const MAX_UNDO_SECONDS: u32 = 120;
const MAX_AHEAD_SECONDS: i64 = 366 * 86_400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailIdentity {
    pub address: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendRequest {
    pub draft: MailDraft,
    pub replaces: Option<String>,
    pub key: String,
    pub send_at: Option<i64>,
    pub undo_seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Submitted {
    pub id: i64,
    pub state: String,
    pub send_at: i64,
    pub subject: String,
    pub addresses: Vec<String>,
    pub statuses: Vec<String>,
    pub details: Vec<String>,
    pub error: String,
    pub draft: Option<i64>,
}

impl Capabilities {
    pub async fn mail_identities(
        &self,
        invocation: &Invocation,
    ) -> CapabilityResult<Vec<MailIdentity>> {
        let (user, mail) = self.owner(invocation).await?;
        let name: String = sqlx::query_scalar("SELECT display_name FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(&self.db)
            .await?;
        let owned = mail.addresses_of(user).await?;
        Ok(owned
            .into_iter()
            .filter(|one| !one.is_catch_all)
            .map(|one| MailIdentity {
                address: format!("{}@{}", one.local_part, one.domain),
                name: name.clone(),
                is_default: one.kind == "primary",
            })
            .collect())
    }

    async fn submitted(&self, user: i64, ids: Vec<i64>) -> CapabilityResult<Vec<Submitted>> {
        Ok(sqlx::query_as(SUBMITTED)
            .bind(user)
            .bind(ids)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn mail_submissions(
        &self,
        invocation: &Invocation,
        ids: &[String],
    ) -> CapabilityResult<Vec<Submitted>> {
        let (user, _) = self.owner(invocation).await?;
        self.submitted(user, numbers(ids, MAX_ASKED)?).await
    }

    async fn queue_letter(
        &self,
        (invocation, call): (&Invocation, &CallBlobs),
        user: i64,
        request: &SendRequest,
    ) -> CapabilityResult<()> {
        let (_, mail) = self.owner(invocation).await?;
        let now = unix_now();
        let undo = i64::from(request.undo_seconds.min(MAX_UNDO_SECONDS));
        let send_at = request.send_at.unwrap_or(now).max(now + undo);
        if send_at > now + MAX_AHEAD_SECONDS {
            return Err(CapabilityError::Limit("at most a year ahead".into()));
        }
        let waiting: i64 = sqlx::query_scalar(WAITING)
            .bind(user)
            .fetch_one(&self.db)
            .await?;
        if waiting >= MAX_WAITING {
            return Err(CapabilityError::Limit("100 messages are waiting".into()));
        }
        let letter = self
            .letter((invocation, call), user, mail, &request.draft)
            .await?;
        let recipients = letter.recipients();
        if recipients.is_empty() {
            return Err(CapabilityError::Invalid("there is no recipient".into()));
        }
        let replaces = request.replaces.as_deref().map(number).transpose()?;
        let delivered = letter.build(false)?;
        let stored = letter.build(true)?;
        let draft = self.store_draft(user, mail, &letter, replaces).await?;
        let added = sqlx::query(INSERT)
            .bind(user)
            .bind(&request.key)
            .bind(draft)
            .bind(&letter.from.address)
            .bind(recipients)
            .bind(&letter.message_id)
            .bind(&letter.subject)
            .bind(stored)
            .bind(delivered)
            .bind(send_at)
            .bind(now)
            .execute(&self.db)
            .await?;
        if added.rows_affected() == 0 {
            mail.drop_draft(user, draft).await?;
        }
        Ok(())
    }

    pub async fn send_mail(
        &self,
        invocation: &Invocation,
        request: &SendRequest,
        call: &CallBlobs,
    ) -> CapabilityResult<Submitted> {
        let (user, _) = self.owner(invocation).await?;
        check_key(&request.key)?;
        let earlier = || {
            sqlx::query_scalar::<_, i64>(EARLIER)
                .bind(user)
                .bind(&request.key)
                .fetch_optional(&self.db)
        };
        if earlier().await?.is_none() {
            self.queue_letter((invocation, call), user, request).await?;
        }
        let id = earlier().await?.ok_or(CapabilityError::Unavailable)?;
        self.submitted(user, vec![id])
            .await?
            .pop()
            .ok_or(CapabilityError::Unavailable)
    }

    pub async fn cancel_mail(&self, invocation: &Invocation, id: &str) -> CapabilityResult<()> {
        let (user, _) = self.owner(invocation).await?;
        let id = number(id)?;
        let removed = sqlx::query(CANCEL)
            .bind(user)
            .bind(id)
            .execute(&self.db)
            .await?;
        if removed.rows_affected() > 0 {
            return Ok(());
        }
        let exists: bool = sqlx::query_scalar(EXISTS)
            .bind(user)
            .bind(id)
            .fetch_one(&self.db)
            .await?;
        Err(if exists {
            CapabilityError::Conflict("it has been sent".into())
        } else {
            CapabilityError::NotFound
        })
    }
}
