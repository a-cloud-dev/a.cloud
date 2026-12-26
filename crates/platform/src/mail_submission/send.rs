use super::compose::{MailAddressee, MailDraft};
use super::{CapabilityError, CapabilityResult, Invocation, OutgoingMail};
use crate::CallBlobs;
use acloud_base::secret::unix_now;
use acloud_core::capabilities::identity::require_user;
use acloud_core::outgoing::{self, NewMessage, Outgoing};

const OWN_ADDRESS: &str = "SELECT display_name, email FROM users
    WHERE id = $1 AND email_confirmed AND email <> ''";
const EARLIER: &str = "SELECT id FROM outgoing_messages
    WHERE user_id = $1 AND plugin_id = $2 AND key = $3";
const RECENT: &str = "SELECT count(*), coalesce(sum(cardinality(recipients)), 0)::bigint
    FROM outgoing_messages WHERE user_id = $1 AND created_at > $2";
const WAITING: &str = "SELECT count(*) FROM outgoing_messages
    WHERE user_id = $1 AND state IN ('waiting', 'sending')";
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

impl OutgoingMail {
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

    pub async fn identities(&self, by: &Invocation) -> CapabilityResult<Vec<MailIdentity>> {
        let user = require_user(&mut *self.db.acquire().await?, by).await?;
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

    pub async fn submissions(
        &self,
        by: &Invocation,
        ids: &[String],
    ) -> CapabilityResult<Vec<Submitted>> {
        let user = require_user(&mut *self.db.acquire().await?, by).await?;
        if ids.len() > MAX_ASKED {
            return Err(CapabilityError::Limit("at most 50 at once".into()));
        }
        let ids = ids
            .iter()
            .map(|id| number(id))
            .collect::<CapabilityResult<_>>()?;
        self.submitted(user, &by.plugin, ids).await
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
        (by, call): (&Invocation, &CallBlobs),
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
            .letter((by, call), (sender, author), &request.draft)
            .await?;
        let recipients = letter.recipients();
        if recipients.is_empty() {
            return Err(CapabilityError::Invalid("there is no recipient".into()));
        }
        self.check_rate(user, recipients.len()).await?;
        let message = NewMessage {
            user,
            app: &by.plugin,
            key: &request.key,
            subject: &letter.subject,
            recipients,
            content: letter.build()?,
            send_at,
        };
        outgoing::put(&mut *self.db.acquire().await?, message).await?;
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

    pub async fn send(
        &self,
        by: &Invocation,
        request: &SendRequest,
        call: &CallBlobs,
    ) -> CapabilityResult<Submitted> {
        let user = require_user(&mut *self.db.acquire().await?, by).await?;
        let (plugin, key) = (by.plugin.as_str(), request.key.as_str());
        if key.is_empty() || key.len() > MAX_KEY {
            return Err(CapabilityError::Invalid("a key has 1 to 128 bytes".into()));
        }
        if self.earlier(user, plugin, key).await?.is_none() {
            self.queue_letter((by, call), user, request).await?;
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

    pub async fn cancel(&self, by: &Invocation, id: &str) -> CapabilityResult<()> {
        let user = require_user(&mut *self.db.acquire().await?, by).await?;
        let id = number(id)?;
        let mut c = self.db.acquire().await?;
        if outgoing::cancel(&mut c, (user, &by.plugin), id).await? {
            return Ok(());
        }
        let exists: bool = sqlx::query_scalar(EXISTS)
            .bind(user)
            .bind(&by.plugin)
            .bind(id)
            .fetch_one(&mut *c)
            .await?;
        Err(if exists {
            CapabilityError::Conflict("it has been sent".into())
        } else {
            CapabilityError::NotFound
        })
    }
}
