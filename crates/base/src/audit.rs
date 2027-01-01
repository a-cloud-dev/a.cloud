use std::collections::BTreeMap;

use sqlx::PgConnection;
use sqlx::types::Json;

use crate::formulas::defused;
use crate::secret::unix_now;
use crate::{Ask, Cursor, Db, Error, MAX_DAYS, Page, Place, Result, Tx, set_settings, settings};

const RETENTION_KEY: &str = "audit_retention_days";
const DEFAULT_RETENTION_DAYS: i64 = 365;
const SECONDS_PER_DAY: i64 = 86_400;
const MAX_PAGE: u16 = 200;
const EXPORT_PAGE: u16 = 200;
const MAX_EXPORTED: usize = 100_000;
const MAX_FIELD: usize = 200;
const MAX_DETAILS: usize = 16;
const SECRET_WORDS: [&str; 11] = [
    "password",
    "secret",
    "token",
    "code",
    "key",
    "credential",
    "hash",
    "assertion",
    "challenge",
    "cookie",
    "nonce",
];
const HEADER: [&str; 10] = [
    "id",
    "time",
    "actor",
    "action",
    "outcome",
    "object_type",
    "object_id",
    "object_label",
    "ip",
    "details",
];

const RECORD: &str = "INSERT INTO audit_events
    (at, actor_id, actor_name, action, outcome, object_type, object_id, object_label, ip, user_agent, details)
    SELECT $1, actor_id,
        CASE WHEN actor_name = '' THEN coalesce((SELECT username FROM users WHERE id = actor_id), '') ELSE actor_name END,
        action, outcome, object_type, object_id, object_label, ip, user_agent, details
    FROM unnest($2::bigint[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[],
        $8::text[], $9::text[], $10::text[], $11::jsonb[])
        AS event(actor_id, actor_name, action, outcome, object_type, object_id, object_label, ip, user_agent, details)";

const SEARCH: &str = "SELECT * FROM audit_events
    WHERE ($1::text IS NULL OR strpos(lower(actor_name), lower($1)) > 0)
      AND ($2::text IS NULL OR EXISTS (SELECT 1 FROM unnest(string_to_array($2, ',')) prefix WHERE starts_with(action, prefix)))
      AND ($3::text IS NULL OR strpos(lower(concat_ws(' ', object_type, object_id, object_label)), lower($3)) > 0)
      AND ($4::text IS NULL OR outcome = $4)
      AND ($5::text IS NULL OR strpos(lower(concat_ws(' ', actor_name, action, object_label, ip, details::text)), lower($5)) > 0)
      AND ($6::bigint IS NULL OR at >= $6)
      AND ($7::bigint IS NULL OR at <= $7)
      AND ($8::bigint IS NULL OR id < $8)
    ORDER BY id DESC LIMIT $9";

const VISITOR: &str = "a visitor";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    Fail,
}

impl Outcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Fail => "fail",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Event {
    pub actor_id: Option<i64>,
    pub actor_name: String,
    pub action: String,
    pub outcome: Outcome,
    pub object_type: String,
    pub object_id: String,
    pub object_label: String,
    pub ip: String,
    pub user_agent: String,
    pub details: BTreeMap<String, String>,
}

impl Event {
    #[must_use]
    pub fn new(actor_id: Option<i64>, action: &str, outcome: Outcome) -> Self {
        Self {
            actor_id,
            actor_name: String::new(),
            action: action.to_owned(),
            outcome,
            object_type: String::new(),
            object_id: String::new(),
            object_label: String::new(),
            ip: String::new(),
            user_agent: String::new(),
            details: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn about(self, kind: &str, id: &str, label: &str) -> Self {
        Self {
            object_type: kind.to_owned(),
            object_id: id.to_owned(),
            object_label: label.to_owned(),
            ..self
        }
    }

    #[must_use]
    pub fn by_a_visitor(self) -> Self {
        Self {
            actor_id: None,
            actor_name: VISITOR.to_owned(),
            ..self
        }
    }

    #[must_use]
    pub fn sent_from(self, address: &str, agent: &str) -> Self {
        Self {
            ip: address.to_owned(),
            user_agent: agent.to_owned(),
            ..self
        }
    }

    #[must_use]
    pub fn with(self, details: BTreeMap<String, String>) -> Self {
        Self { details, ..self }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Recorded {
    pub id: i64,
    pub at: i64,
    pub actor_id: Option<i64>,
    pub actor_name: String,
    pub action: String,
    pub outcome: String,
    pub object_type: String,
    pub object_id: String,
    pub object_label: String,
    pub ip: String,
    pub user_agent: String,
    pub details: Json<BTreeMap<String, String>>,
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub actor: Option<String>,
    pub action: Option<String>,
    pub object: Option<String>,
    pub outcome: Option<String>,
    pub text: Option<String>,
    pub from: Option<i64>,
    pub to: Option<i64>,
}

fn column<T>(events: &[Event], of: impl Fn(&Event) -> T) -> Vec<T> {
    events.iter().map(of).collect()
}

pub async fn record(tx: &mut Tx, events: &[Event]) -> Result<()> {
    if events.is_empty() {
        return Ok(());
    }
    append(tx.conn().await?, events).await
}

pub async fn note(db: &Db, event: Event) -> Result<()> {
    append(&mut *db.connection().await?, &[event]).await
}

pub async fn append(c: &mut PgConnection, events: &[Event]) -> Result<()> {
    sqlx::query(RECORD)
        .bind(unix_now())
        .bind(column(events, |one| one.actor_id))
        .bind(column(events, |one| clip(&one.actor_name)))
        .bind(column(events, |one| clip(&one.action)))
        .bind(column(events, |one| one.outcome.as_str()))
        .bind(column(events, |one| clip(&one.object_type)))
        .bind(column(events, |one| clip(&one.object_id)))
        .bind(column(events, |one| clip(&one.object_label)))
        .bind(column(events, |one| clip(&one.ip)))
        .bind(column(events, |one| clip(&one.user_agent)))
        .bind(column(events, |one| Json(scrub(&one.details))))
        .execute(c)
        .await?;
    Ok(())
}

pub async fn search(c: &mut PgConnection, filter: &Filter, ask: &Ask) -> Result<Page<Recorded>> {
    let before = match &ask.from {
        Place::After(Cursor(text)) => Some(
            text.parse::<i64>()
                .map_err(|_| Error::invalid("cursor", "is not one of this list"))?,
        ),
        Place::Start | Place::Showing(_) => None,
    };
    let limit = ask.limit.clamp(1, MAX_PAGE);
    let mut items: Vec<Recorded> = sqlx::query_as(SEARCH)
        .bind(present(filter.actor.as_deref()))
        .bind(present(filter.action.as_deref()))
        .bind(present(filter.object.as_deref()))
        .bind(present(filter.outcome.as_deref()))
        .bind(present(filter.text.as_deref()))
        .bind(filter.from)
        .bind(filter.to)
        .bind(before)
        .bind(i64::from(limit) + 1)
        .fetch_all(c)
        .await?;
    let has_more = items.len() > usize::from(limit);
    items.truncate(usize::from(limit));
    let next = items
        .last()
        .filter(|_| has_more)
        .map(|last| Cursor(last.id.to_string()));
    Ok(Page {
        items,
        next,
        total: None,
    })
}

pub async fn export(c: &mut PgConnection, filter: &Filter) -> Result<Vec<u8>> {
    let unwritable = |error: csv::Error| Error::invalid("export", error.to_string());
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADER).map_err(unwritable)?;
    let mut ask = Ask::first(EXPORT_PAGE);
    let mut written = 0;
    while written < MAX_EXPORTED {
        let page = search(c, filter, &ask).await?;
        for event in &page.items {
            writer.write_record(row(event)).map_err(unwritable)?;
        }
        written += page.items.len();
        let Some(next) = page.next else { break };
        ask.from = Place::After(next);
    }
    writer
        .into_inner()
        .map_err(|error| Error::invalid("export", error.to_string()))
}

pub async fn retention_days(c: &mut PgConnection) -> Result<i64> {
    let stored = settings(c, &[RETENTION_KEY]).await?.remove(RETENTION_KEY);
    Ok(stored.map_or(DEFAULT_RETENTION_DAYS, |text| {
        let days = text.parse().ok();
        days.filter(|days| (0..=MAX_DAYS).contains(days))
            .unwrap_or(0)
    }))
}

pub async fn set_retention_days(tx: &mut Tx, days: i64) -> Result<()> {
    if !(0..=MAX_DAYS).contains(&days) {
        return Err(Error::invalid(
            "retentionDays",
            "use 0 to keep everything, or 1 to 36500 days",
        ));
    }
    set_settings(tx, &[(RETENTION_KEY, Some(&days.to_string()))]).await
}

pub async fn purge_expired(db: &Db) -> Result<u64> {
    let mut tx = db.begin();
    let days = retention_days(tx.conn().await?).await?;
    if days == 0 {
        return Ok(0);
    }
    sqlx::query("SELECT set_config('acloud.audit_purge', 'on', true)")
        .execute(tx.conn().await?)
        .await?;
    let removed = sqlx::query("DELETE FROM audit_events WHERE at < $1")
        .bind(unix_now() - days * SECONDS_PER_DAY)
        .execute(tx.conn().await?)
        .await?;
    tx.commit().await?;
    Ok(removed.rows_affected())
}

#[must_use]
pub fn text_details(details: serde_json::Value) -> BTreeMap<String, String> {
    let serde_json::Value::Object(fields) = details else {
        return BTreeMap::new();
    };
    fields
        .into_iter()
        .filter_map(|(key, value)| match value {
            serde_json::Value::Null => None,
            serde_json::Value::String(text) => Some((key, text)),
            other => Some((key, other.to_string())),
        })
        .collect()
}

fn present(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

#[must_use]
pub fn columns(event: &Event) -> serde_json::Value {
    serde_json::json!({
        "actor_id": event.actor_id,
        "action": clip(&event.action),
        "outcome": event.outcome.as_str(),
        "object_type": clip(&event.object_type),
        "object_id": clip(&event.object_id),
        "object_label": clip(&event.object_label),
        "details": scrub(&event.details),
    })
}

fn clip(text: &str) -> String {
    text.chars().take(MAX_FIELD).collect()
}

fn scrub(details: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    details
        .iter()
        .take(MAX_DETAILS)
        .map(|(key, value)| {
            let lowered = key.to_lowercase();
            let value = if SECRET_WORDS.iter().any(|word| lowered.contains(word)) {
                "[redacted]".to_owned()
            } else {
                clip(value)
            };
            (clip(key), value)
        })
        .collect()
}

fn row(event: &Recorded) -> [String; 10] {
    let details = event
        .details
        .0
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("; ");
    [
        event.id.to_string(),
        event.at.to_string(),
        defused(&event.actor_name),
        defused(&event.action),
        defused(&event.outcome),
        defused(&event.object_type),
        defused(&event.object_id),
        defused(&event.object_label),
        defused(&event.ip),
        defused(&details),
    ]
}
