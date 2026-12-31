use acloud_base::Result;
use acloud_base::clock::seconds;
use acloud_base::secret::unix_now;
use sqlx::PgConnection;

use crate::{Error, Letter};

const CLAIM: &str = include_str!("../sql/claim.sql");
const RELEASE: &str = "UPDATE outgoing_messages SET claimed_until = 0, claimed_by = NULL
    WHERE claimed_by = ANY($1) AND state = 'sending'";
const PUT: &str = "INSERT INTO outgoing_messages (user_id, plugin_id, key, subject, recipients,
        statuses, details, content, send_at, created_at)
    VALUES ($1, $2, $3, $4, $5, array_fill('pending'::text, ARRAY[cardinality($5)]),
        array_fill(''::text, ARRAY[cardinality($5)]), $6, $7, $8)
    ON CONFLICT (user_id, plugin_id, key) DO NOTHING";
const FIND: &str = "SELECT id FROM outgoing_messages
    WHERE user_id = $1 AND plugin_id = $2 AND key = $3";
const RECENT: &str = "SELECT count(*) FILTER (WHERE state IN ('waiting', 'sending')),
        count(*) FILTER (WHERE created_at > $2),
        coalesce(sum(cardinality(recipients)) FILTER (WHERE created_at > $2), 0)::bigint
    FROM outgoing_messages WHERE user_id = $1";
const SUBMISSIONS: &str = "SELECT id, state, send_at, subject, recipients AS addresses, statuses,
        details, error
    FROM outgoing_messages
    WHERE user_id = $1 AND plugin_id = $2 AND (id = ANY($3) OR cardinality($3) = 0)
    ORDER BY id DESC LIMIT 50";
const CANCEL: &str = "DELETE FROM outgoing_messages
    WHERE user_id = $1 AND plugin_id = $2 AND id = $3 AND state = 'waiting'";
const SETTLE: &str = "UPDATE outgoing_messages SET state = $2, statuses = $3, details = $4,
        error = $5, claimed_by = NULL, content = CASE WHEN $2 = 'sending' THEN content END,
        claimed_until = coalesce(extract(epoch FROM now())::bigint + $6, 0)
    WHERE id = $1 AND attempts = $7 AND state = 'sending'";
const FAIL_OVERDUE: &str = "UPDATE outgoing_messages
    SET state = 'failed', statuses = array_replace(statuses, 'pending', 'failed'),
        error = 'the app was removed when this was due', content = NULL
    WHERE plugin_id = $1 AND state IN ('waiting', 'sending') AND send_at <= $2";
const FORGET_FINISHED: &str = "DELETE FROM outgoing_messages
    WHERE state IN ('sent', 'failed') AND send_at < $1";
pub const FORGET: &str = "DELETE FROM outgoing_messages WHERE plugin_id = $1";

const MAX_KEY: usize = 128;
const MAX_UNDO_SECONDS: u32 = 120;
const MAX_AHEAD_SECONDS: i64 = 366 * 86_400;
const MAX_WAITING: i64 = 100;
const WINDOW_SECONDS: i64 = 3600;
const MESSAGES_PER_WINDOW: i64 = 100;
const RECIPIENTS_PER_WINDOW: i64 = 500;
const CLAIM_SECONDS: i64 = 300;
const RETRY_SECONDS: [i64; 5] = [60, 300, 1800, 7200, 21_600];
pub const MAX_ATTEMPTS: usize = RETRY_SECONDS.len() + 1;

const PENDING: &str = "pending";
const DELIVERED: &str = "delivered";
const FAILED: &str = "failed";

#[derive(Clone, Copy, Debug)]
pub struct Owner<'a> {
    pub user: i64,
    pub app: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct Order<'a> {
    pub key: &'a str,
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

pub async fn find(c: &mut PgConnection, by: Owner<'_>, key: &str) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(FIND)
        .bind(by.user)
        .bind(by.app)
        .bind(key)
        .fetch_optional(c)
        .await?)
}

async fn check_rate(c: &mut PgConnection, user: i64, recipients: usize) -> crate::Result<()> {
    let (waiting, messages, people): (i64, i64, i64) = sqlx::query_as(RECENT)
        .bind(user)
        .bind(unix_now() - WINDOW_SECONDS)
        .fetch_one(c)
        .await?;
    if waiting >= MAX_WAITING {
        return Err(Error::Limit("100 messages are waiting"));
    }
    let people = people.saturating_add(i64::try_from(recipients).unwrap_or(i64::MAX));
    if messages >= MESSAGES_PER_WINDOW || people > RECIPIENTS_PER_WINDOW {
        return Err(Error::Limit("100 messages to 500 recipients an hour"));
    }
    Ok(())
}

pub async fn put(
    c: &mut PgConnection,
    by: Owner<'_>,
    letter: Letter,
    order: Order<'_>,
) -> crate::Result<i64> {
    if order.key.is_empty() || order.key.len() > MAX_KEY {
        return Err(Error::Invalid("a key has 1 to 128 bytes"));
    }
    let now = seconds(c).await?;
    let undo = i64::from(order.undo_seconds.min(MAX_UNDO_SECONDS));
    let send_at = order.send_at.unwrap_or(now).max(now + undo);
    if send_at > now + MAX_AHEAD_SECONDS {
        return Err(Error::Limit("at most a year ahead"));
    }
    check_rate(c, by.user, letter.recipients.len()).await?;
    sqlx::query(PUT)
        .bind(by.user)
        .bind(by.app)
        .bind(order.key)
        .bind(letter.subject)
        .bind(letter.recipients)
        .bind(letter.content)
        .bind(send_at)
        .bind(now)
        .execute(&mut *c)
        .await?;
    let found = find(c, by, order.key).await?;
    Ok(found.ok_or(acloud_base::Error::NotFound)?)
}

pub async fn submissions(
    c: &mut PgConnection,
    by: Owner<'_>,
    ids: &[i64],
) -> Result<Vec<Submitted>> {
    Ok(sqlx::query_as(SUBMISSIONS)
        .bind(by.user)
        .bind(by.app)
        .bind(ids)
        .fetch_all(c)
        .await?)
}

pub async fn cancel(c: &mut PgConnection, by: Owner<'_>, id: i64) -> crate::Result<()> {
    let removed = sqlx::query(CANCEL)
        .bind(by.user)
        .bind(by.app)
        .bind(id)
        .execute(&mut *c)
        .await?;
    if removed.rows_affected() > 0 {
        return Ok(());
    }
    Err(if submissions(c, by, &[id]).await?.is_empty() {
        acloud_base::Error::NotFound.into()
    } else {
        Error::Sent
    })
}

pub async fn fail_overdue(c: &mut PgConnection, app: &str) -> Result<()> {
    sqlx::query(FAIL_OVERDUE)
        .bind(app)
        .bind(unix_now())
        .execute(c)
        .await?;
    Ok(())
}

pub async fn forget_app(c: &mut PgConnection, app: &str) -> Result<()> {
    sqlx::query(FORGET).bind(app).execute(c).await?;
    Ok(())
}

pub async fn forget_finished(c: &mut PgConnection, before: i64) -> Result<u64> {
    let forgotten = sqlx::query(FORGET_FINISHED).bind(before).execute(c).await?;
    Ok(forgotten.rows_affected())
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Due {
    pub id: i64,
    pub recipients: Vec<String>,
    pub statuses: Vec<String>,
    pub details: Vec<String>,
    pub content: Vec<u8>,
    pub attempts: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Accepted,
    Later(String),
    Refused(String),
}

pub type Attempt = Vec<Reply>;

impl Due {
    pub fn waiting(&self) -> Vec<String> {
        self.recipients
            .iter()
            .zip(&self.statuses)
            .filter(|(_, status)| *status == PENDING)
            .map(|(address, _)| address.clone())
            .collect()
    }

    fn after(&self, attempt: Attempt) -> (Vec<String>, Vec<String>) {
        let mut replies = attempt.into_iter();
        let known = self.statuses.iter().zip(&self.details);
        known
            .map(|(status, detail)| {
                let reply = (status == PENDING).then(|| replies.next()).flatten();
                match reply {
                    Some(Reply::Accepted) => (DELIVERED.to_owned(), String::new()),
                    Some(Reply::Refused(why)) => (FAILED.to_owned(), why),
                    Some(Reply::Later(why)) => (status.clone(), why),
                    None => (status.clone(), detail.clone()),
                }
            })
            .unzip()
    }

    fn retry_after(&self) -> Option<i64> {
        let attempt = usize::try_from(self.attempts).unwrap_or(MAX_ATTEMPTS);
        RETRY_SECONDS.get(attempt.saturating_sub(1)).copied()
    }
}

pub async fn claim(c: &mut PgConnection, by: &str) -> Result<Option<Due>> {
    Ok(sqlx::query_as(CLAIM)
        .bind(CLAIM_SECONDS)
        .bind(by)
        .fetch_optional(c)
        .await?)
}

pub async fn release(c: &mut PgConnection, gone: &[String]) -> Result<u64> {
    let released = sqlx::query(RELEASE).bind(gone).execute(c).await?;
    Ok(released.rows_affected())
}

fn given_up(status: String) -> String {
    if status == PENDING {
        FAILED.to_owned()
    } else {
        status
    }
}

pub async fn settle(c: &mut PgConnection, due: &Due, attempt: Attempt) -> Result<()> {
    let (statuses, details) = due.after(attempt);
    let has = |wanted: &str| statuses.iter().any(|status| status == wanted);
    let retry = due.retry_after().filter(|_| has(PENDING));
    let state = match retry {
        Some(_) => "sending",
        None if has(DELIVERED) => "sent",
        None => FAILED,
    };
    let error = details.first().filter(|_| state == FAILED);
    let error = error.cloned().unwrap_or_default();
    let statuses = match retry {
        Some(_) => statuses,
        None => statuses.into_iter().map(given_up).collect(),
    };
    sqlx::query(SETTLE)
        .bind(due.id)
        .bind(state)
        .bind(statuses)
        .bind(details)
        .bind(error)
        .bind(retry)
        .bind(due.attempts)
        .execute(c)
        .await?;
    Ok(())
}
