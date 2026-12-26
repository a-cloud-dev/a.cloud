use acloud_apps::Returned;
use sqlx::PgConnection;

use super::Outgoing;
use crate::Result;
use crate::secret::unix_now;

const CLAIM: &str = include_str!("../../sql/outgoing/claim.sql");
const PUT: &str = "INSERT INTO outgoing_messages (user_id, plugin_id, key, subject, recipients,
        statuses, details, content, send_at, created_at)
    VALUES ($1, $2, $3, $4, $5, array_fill('pending'::text, ARRAY[cardinality($5)]),
        array_fill(''::text, ARRAY[cardinality($5)]), $6, $7, $8)
    ON CONFLICT (user_id, plugin_id, key) DO NOTHING";
const CANCEL: &str = "DELETE FROM outgoing_messages
    WHERE user_id = $1 AND plugin_id = $2 AND id = $3 AND state = 'waiting'";
const SETTLE: &str = "UPDATE outgoing_messages SET state = $2, statuses = $3, details = $4,
        error = $5, claimed_until = $6, content = CASE WHEN $2 = 'sending' THEN content END
    WHERE id = $1";
const FORGET: &str = "DELETE FROM outgoing_messages
    WHERE state IN ('sent', 'failed') AND send_at < $1";
const FAIL_OVERDUE: &str = "UPDATE outgoing_messages
    SET state = 'failed', statuses = array_replace(statuses, 'pending', 'failed'),
        error = 'the app was removed when this was due', content = NULL
    WHERE plugin_id = $1 AND state IN ('waiting', 'sending') AND send_at <= $2";
const CLAIM_SECONDS: i64 = 300;
const RETRY_SECONDS: [i64; 5] = [60, 300, 1800, 7200, 21_600];
pub const MAX_ATTEMPTS: usize = RETRY_SECONDS.len() + 1;

const PENDING: &str = "pending";
const DELIVERED: &str = "delivered";
const FAILED: &str = "failed";

pub struct NewMessage<'a> {
    pub user: i64,
    pub app: &'a str,
    pub key: &'a str,
    pub subject: &'a str,
    pub recipients: Vec<String>,
    pub content: Vec<u8>,
    pub send_at: i64,
}

pub async fn put(c: &mut PgConnection, message: NewMessage<'_>) -> Result<()> {
    sqlx::query(PUT)
        .bind(message.user)
        .bind(message.app)
        .bind(message.key)
        .bind(message.subject)
        .bind(message.recipients)
        .bind(message.content)
        .bind(message.send_at)
        .bind(unix_now())
        .execute(c)
        .await?;
    Ok(())
}

pub async fn cancel(c: &mut PgConnection, (user, app): (i64, &str), id: i64) -> Result<bool> {
    let removed = sqlx::query(CANCEL)
        .bind(user)
        .bind(app)
        .bind(id)
        .execute(c)
        .await?;
    Ok(removed.rows_affected() > 0)
}

pub async fn fail_overdue(c: &mut PgConnection, returned: Returned) -> Result<()> {
    let Some(app) = returned.app() else {
        return Ok(());
    };
    sqlx::query(FAIL_OVERDUE)
        .bind(app)
        .bind(unix_now())
        .execute(c)
        .await?;
    Ok(())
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

    fn after(self, attempt: Attempt) -> Self {
        let mut replies = attempt.into_iter();
        let (statuses, details) = self
            .statuses
            .into_iter()
            .zip(self.details)
            .map(|(status, detail)| {
                if status != PENDING {
                    return (status, detail);
                }
                match replies.next() {
                    Some(Reply::Accepted) => (DELIVERED.to_owned(), String::new()),
                    Some(Reply::Refused(why)) => (FAILED.to_owned(), why),
                    Some(Reply::Later(why)) => (status, why),
                    None => (status, detail),
                }
            })
            .unzip();
        Self {
            statuses,
            details,
            ..self
        }
    }

    fn given_up(self) -> Self {
        let statuses = self.statuses.into_iter();
        Self {
            statuses: statuses
                .map(|status| {
                    if status == PENDING {
                        FAILED.to_owned()
                    } else {
                        status
                    }
                })
                .collect(),
            ..self
        }
    }

    fn retry_after(&self) -> Option<i64> {
        let attempt = usize::try_from(self.attempts).unwrap_or(MAX_ATTEMPTS);
        RETRY_SECONDS.get(attempt.saturating_sub(1)).copied()
    }
}

impl Outgoing {
    pub async fn claim(&self) -> Result<Option<Due>> {
        let now = unix_now();
        Ok(sqlx::query_as(CLAIM)
            .bind(now)
            .bind(now + CLAIM_SECONDS)
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn settle(&self, due: Due, attempt: Attempt) -> Result<()> {
        let due = due.after(attempt);
        let retry = due.retry_after().filter(|_| !due.waiting().is_empty());
        let (due, state, until) = match retry {
            Some(delay) => (due, "sending", unix_now() + delay),
            None => {
                let due = due.given_up();
                let reached = due.statuses.iter().any(|status| status == DELIVERED);
                (due, if reached { "sent" } else { FAILED }, 0)
            }
        };
        let error = if state == FAILED {
            due.details.first().cloned().unwrap_or_default()
        } else {
            String::new()
        };
        sqlx::query(SETTLE)
            .bind(due.id)
            .bind(state)
            .bind(due.statuses)
            .bind(due.details)
            .bind(error)
            .bind(until)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn forget(&self, before: i64) -> Result<u64> {
        Ok(sqlx::query(FORGET)
            .bind(before)
            .execute(&self.db)
            .await?
            .rows_affected())
    }
}
