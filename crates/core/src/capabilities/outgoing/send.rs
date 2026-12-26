use super::compose::{MailAddressee, MailDraft};
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::capabilities::CallBlobs;
use crate::capabilities::identity::require_user;
use crate::outgoing::Outgoing;
use crate::secret::unix_now;

const OWN_ADDRESS: &str = "SELECT display_name, email FROM users
    WHERE id = $1 AND email_confirmed AND email <> ''";
const EARLIER: &str = "SELECT id FROM outgoing_messages
    WHERE user_id = $1 AND plugin_id = $2 AND key = $3";
const RECENT: &str = "SELECT count(*), coalesce(sum(cardinality(recipients)), 0)::bigint
    FROM outgoing_messages WHERE user_id = $1 AND created_at > $2";
const WAITING: &str = "SELECT count(*) FROM outgoing_messages
    WHERE user_id = $1 AND state IN ('waiting', 'sending')";
const INSERT: &str = "INSERT INTO outgoing_messages (user_id, plugin_id, key, subject, recipients,
        statuses, details, content, send_at, created_at)
    VALUES ($1, $2, $3, $4, $5, array_fill('pending'::text, ARRAY[cardinality($5)]),
        array_fill(''::text, ARRAY[cardinality($5)]), $6, $7, $8)
    ON CONFLICT (user_id, plugin_id, key) DO NOTHING";
const CANCEL: &str = "DELETE FROM outgoing_messages
    WHERE user_id = $1 AND plugin_id = $2 AND id = $3 AND state = 'waiting'";
const EXISTS: &str = "SELECT EXISTS (SELECT 1 FROM outgoing_messages
    WHERE user_id = $1 AND plugin_id = $2 AND id = $3)";
const SUBMITTED: &str = "SELECT id, state, send_at, subject, recipients AS addresses, statuses,
        details, error
    FROM outgoing_messages
    WHERE user_id = $1 AND plugin_id = $2 AND (id = ANY($3) OR cardinality($3) = 0)
    ORDER BY id DESC LIMIT 50";

const MAX_WAITING: i64 = 100;
const MAX_ASKED: usize = 50;
const MAX_KEY: usize = 128;
const MAX_UNDO_SECONDS: u32 = 120;
const MAX_AHEAD_SECONDS: i64 = 366 * 86_400;
const WINDOW_SECONDS: i64 = 3600;
const MESSAGES_PER_WINDOW: i64 = 100;
const RECIPIENTS_PER_WINDOW: i64 = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailIdentity {
    pub address: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendRequest {
    pub draft: MailDraft,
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
}

fn number(id: &str) -> CapabilityResult<i64> {
    id.parse().map_err(|_| CapabilityError::NotFound)
}

fn too_many() -> CapabilityError {
    CapabilityError::Limit("100 messages to 500 recipients an hour".into())
}

impl Capabilities {
    async fn sender(&self) -> CapabilityResult<Option<String>> {
        let server = Outgoing::new(self.db.clone()).server().await?;
        Ok(server.map(|server| server.sender))
    }

    async fn own_address(&self, user: i64) -> CapabilityResult<Option<MailAddressee>> {
        let found: Option<(String, String)> = sqlx::query_as(OWN_ADDRESS)
            .bind(user)
            .fetch_optional(&self.db)
            .await?;
        Ok(found.map(|(name, address)| MailAddressee { name, address }))
    }

    pub async fn mail_identities(
        &self,
        invocation: &Invocation,
    ) -> CapabilityResult<Vec<MailIdentity>> {
        let user = require_user(&mut *self.db.acquire().await?, invocation).await?;
        if self.sender().await?.is_none() {
            return Ok(Vec::new());
        }
        let own = self.own_address(user).await?.into_iter();
        Ok(own
            .map(|own| MailIdentity {
                address: own.address,
                name: own.name,
                is_default: true,
            })
            .collect())
    }

    async fn submitted(
        &self,
        user: i64,
        plugin: &str,
        ids: Vec<i64>,
    ) -> CapabilityResult<Vec<Submitted>> {
        Ok(sqlx::query_as(SUBMITTED)
            .bind(user)
            .bind(plugin)
            .bind(ids)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn mail_submissions(
        &self,
        invocation: &Invocation,
        ids: &[String],
    ) -> CapabilityResult<Vec<Submitted>> {
        let user = require_user(&mut *self.db.acquire().await?, invocation).await?;
        if ids.len() > MAX_ASKED {
            return Err(CapabilityError::Limit("at most 50 at once".into()));
        }
        let ids = ids
            .iter()
            .map(|id| number(id))
            .collect::<CapabilityResult<_>>()?;
        self.submitted(user, &invocation.plugin, ids).await
    }

    async fn check_rate(&self, user: i64, recipients: usize) -> CapabilityResult<()> {
        let waiting: i64 = sqlx::query_scalar(WAITING)
            .bind(user)
            .fetch_one(&self.db)
            .await?;
        if waiting >= MAX_WAITING {
            return Err(CapabilityError::Limit("100 messages are waiting".into()));
        }
        let (messages, people): (i64, i64) = sqlx::query_as(RECENT)
            .bind(user)
            .bind(unix_now() - WINDOW_SECONDS)
            .fetch_one(&self.db)
            .await?;
        let people = people.saturating_add(i64::try_from(recipients).unwrap_or(i64::MAX));
        if messages >= MESSAGES_PER_WINDOW || people > RECIPIENTS_PER_WINDOW {
            return Err(too_many());
        }
        Ok(())
    }

    async fn queue_letter(
        &self,
        (invocation, call): (&Invocation, &CallBlobs),
        user: i64,
        request: &SendRequest,
    ) -> CapabilityResult<()> {
        let sender = self.sender().await?.ok_or(CapabilityError::Unavailable)?;
        let author = self
            .own_address(user)
            .await?
            .filter(|own| own.address.eq_ignore_ascii_case(&request.draft.identity))
            .ok_or(CapabilityError::Denied)?;
        let now = unix_now();
        let undo = i64::from(request.undo_seconds.min(MAX_UNDO_SECONDS));
        let send_at = request.send_at.unwrap_or(now).max(now + undo);
        if send_at > now + MAX_AHEAD_SECONDS {
            return Err(CapabilityError::Limit("at most a year ahead".into()));
        }
        let letter = self
            .letter((invocation, call), (sender, author), &request.draft)
            .await?;
        let recipients = letter.recipients();
        if recipients.is_empty() {
            return Err(CapabilityError::Invalid("there is no recipient".into()));
        }
        self.check_rate(user, recipients.len()).await?;
        sqlx::query(INSERT)
            .bind(user)
            .bind(&invocation.plugin)
            .bind(&request.key)
            .bind(&letter.subject)
            .bind(recipients)
            .bind(letter.build()?)
            .bind(send_at)
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    async fn earlier(&self, user: i64, plugin: &str, key: &str) -> CapabilityResult<Option<i64>> {
        Ok(sqlx::query_scalar(EARLIER)
            .bind(user)
            .bind(plugin)
            .bind(key)
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn send_mail(
        &self,
        invocation: &Invocation,
        request: &SendRequest,
        call: &CallBlobs,
    ) -> CapabilityResult<Submitted> {
        let user = require_user(&mut *self.db.acquire().await?, invocation).await?;
        let (plugin, key) = (invocation.plugin.as_str(), request.key.as_str());
        if key.is_empty() || key.len() > MAX_KEY {
            return Err(CapabilityError::Invalid("a key has 1 to 128 bytes".into()));
        }
        if self.earlier(user, plugin, key).await?.is_none() {
            self.queue_letter((invocation, call), user, request).await?;
        }
        let id = self
            .earlier(user, plugin, key)
            .await?
            .ok_or(CapabilityError::Unavailable)?;
        self.submitted(user, plugin, vec![id])
            .await?
            .pop()
            .ok_or(CapabilityError::Unavailable)
    }

    pub async fn cancel_mail(&self, invocation: &Invocation, id: &str) -> CapabilityResult<()> {
        let user = require_user(&mut *self.db.acquire().await?, invocation).await?;
        let id = number(id)?;
        let removed = sqlx::query(CANCEL)
            .bind(user)
            .bind(&invocation.plugin)
            .bind(id)
            .execute(&self.db)
            .await?;
        if removed.rows_affected() > 0 {
            return Ok(());
        }
        let exists: bool = sqlx::query_scalar(EXISTS)
            .bind(user)
            .bind(&invocation.plugin)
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
