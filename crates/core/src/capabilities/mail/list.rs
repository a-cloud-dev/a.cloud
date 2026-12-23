use super::{
    Capabilities, CapabilityError, CapabilityResult, Invocation, MailAddressee, number, numbers,
};

const IN_MAILBOX: &str = include_str!("../../../sql/port/mail_threads_in_mailbox.sql");
const EVERYWHERE: &str = include_str!("../../../sql/port/mail_threads_everywhere.sql");
const HEADERS: &str = include_str!("../../../sql/port/mail_headers.sql");
const PEOPLE: &str = "SELECT DISTINCT ON (from_address) from_text, from_address FROM (
        SELECT from_text, from_address, internal_date FROM mail_messages
        WHERE user_id = $1 AND from_text ILIKE $2 ESCAPE '\\' AND from_address <> ''
        ORDER BY internal_date DESC LIMIT 500) recent
    ORDER BY from_address, internal_date DESC LIMIT $3";

const MAX_PAGE: u32 = 100;
const MAX_TEXT: usize = 200;
const MAX_THREADS: usize = 50;
const MAX_HEADERS: i64 = 500;
const MAX_PEOPLE: u32 = 20;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailQuery {
    pub mailbox: Option<String>,
    pub text: String,
    pub label: String,
    pub unread: bool,
    pub starred: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct MailThread {
    pub id: i64,
    pub mailbox: i64,
    pub message: i64,
    pub subject: String,
    pub sender: String,
    pub sender_address: String,
    pub recipients: String,
    pub preview: String,
    pub labels: Vec<String>,
    pub messages: i64,
    pub unread: i64,
    pub is_starred: bool,
    pub has_attachments: bool,
    pub is_draft: bool,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadPage {
    pub items: Vec<MailThread>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct MailHeader {
    pub id: i64,
    pub thread: i64,
    pub mailboxes: Vec<i64>,
    pub subject: String,
    pub sender: String,
    pub sender_address: String,
    pub recipients: String,
    pub copies: String,
    pub labels: Vec<String>,
    pub is_read: bool,
    pub is_starred: bool,
    pub is_draft: bool,
    pub is_answered: bool,
    pub preview: String,
    pub has_attachments: bool,
    pub size: i64,
    pub at: i64,
}

pub(super) fn pattern(text: &str) -> CapabilityResult<String> {
    if text.chars().count() > MAX_TEXT {
        return Err(CapabilityError::Limit("the text is too long".into()));
    }
    if text.trim().is_empty() {
        return Ok(String::new());
    }
    let escaped = text
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Ok(format!("%{escaped}%"))
}

fn cursor(after: Option<&str>) -> CapabilityResult<(i64, i64)> {
    let Some(after) = after else {
        return Ok((i64::MAX, i64::MAX));
    };
    let (at, id) = after
        .split_once('.')
        .ok_or_else(|| CapabilityError::Invalid("the cursor is not from this list".into()))?;
    Ok((number(at)?, number(id)?))
}

impl Capabilities {
    pub async fn mail_threads(
        &self,
        invocation: &Invocation,
        query: &MailQuery,
        after: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<ThreadPage> {
        let (user, _) = self.owner(invocation).await?;
        let (at, id) = cursor(after)?;
        let mailbox = query.mailbox.as_deref().map(number).transpose()?;
        let limit = i64::from(limit.clamp(1, MAX_PAGE));
        let statement = match mailbox {
            Some(_) => IN_MAILBOX,
            None => EVERYWHERE,
        };
        let items: Vec<MailThread> = sqlx::query_as(statement)
            .bind(user)
            .bind(mailbox)
            .bind(at)
            .bind(id)
            .bind(limit)
            .bind(pattern(&query.text)?)
            .bind(query.label.to_ascii_lowercase())
            .bind(query.unread)
            .bind(query.starred)
            .fetch_all(&self.db)
            .await?;
        let is_full = i64::try_from(items.len()).unwrap_or_default() == limit;
        let next = items
            .last()
            .filter(|_| is_full)
            .map(|last| format!("{}.{}", last.at, last.id));
        Ok(ThreadPage { items, next })
    }

    pub async fn mail_headers(
        &self,
        invocation: &Invocation,
        threads: &[String],
    ) -> CapabilityResult<Vec<MailHeader>> {
        let (user, _) = self.owner(invocation).await?;
        Ok(sqlx::query_as(HEADERS)
            .bind(user)
            .bind(numbers(threads, MAX_THREADS)?)
            .bind(MAX_HEADERS)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn mail_recent_people(
        &self,
        invocation: &Invocation,
        text: &str,
        limit: u32,
    ) -> CapabilityResult<Vec<MailAddressee>> {
        let (user, _) = self.owner(invocation).await?;
        let wanted = pattern(text)?;
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let found: Vec<(String, String)> = sqlx::query_as(PEOPLE)
            .bind(user)
            .bind(wanted)
            .bind(i64::from(limit.min(MAX_PEOPLE)))
            .fetch_all(&self.db)
            .await?;
        Ok(found
            .into_iter()
            .map(|(name, address)| MailAddressee { name, address })
            .collect())
    }
}
