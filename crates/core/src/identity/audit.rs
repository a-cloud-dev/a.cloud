use std::collections::BTreeMap;

use acloud_base::{Db, MAX_DAYS, set_settings, settings};
use sqlx::{PgConnection, PgPool};

use crate::Result;
use crate::secret::unix_now;

const RETENTION_KEY: &str = "audit_retention_days";
const DEFAULT_RETENTION_DAYS: i64 = 365;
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
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    Fail,
}

impl Outcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Fail => "fail",
        }
    }
}

#[derive(Clone, Debug)]
pub struct NewAuditEvent {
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

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct AuditEvent {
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
    pub details: sqlx::types::Json<BTreeMap<String, String>>,
}

pub(crate) async fn record_audit_in(conn: &mut PgConnection, event: NewAuditEvent) -> Result<i64> {
    let details = sqlx::types::Json(scrub(event.details));
    Ok(sqlx::query_scalar(
        "INSERT INTO audit_events
           (at, actor_id, actor_name, action, outcome, object_type, object_id, object_label, ip, user_agent, details)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING id",
    )
    .bind(unix_now())
    .bind(event.actor_id)
    .bind(clip(&event.actor_name))
    .bind(clip(&event.action))
    .bind(event.outcome.as_str())
    .bind(clip(&event.object_type))
    .bind(clip(&event.object_id))
    .bind(clip(&event.object_label))
    .bind(clip(&event.ip))
    .bind(clip(&event.user_agent))
    .bind(details)
    .fetch_one(conn)
    .await?)
}

#[derive(Clone)]
pub struct Audit {
    pub(super) db: PgPool,
}

impl Audit {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn record(&self, event: NewAuditEvent) -> Result<i64> {
        record_audit_in(&mut *self.db.acquire().await?, event).await
    }

    pub async fn retention_days(&self) -> Result<i64> {
        let mut conn = self.db.acquire().await?;
        let stored = settings(&mut conn, &[RETENTION_KEY])
            .await?
            .remove(RETENTION_KEY);
        Ok(stored.map_or(DEFAULT_RETENTION_DAYS, |text| {
            let days = text.parse().ok();
            days.filter(|days| (0..=MAX_DAYS).contains(days))
                .unwrap_or(0)
        }))
    }

    pub async fn set_retention_days(&self, days: i64) -> Result<()> {
        if !(0..=MAX_DAYS).contains(&days) {
            return Err(crate::Error::invalid(
                "retentionDays",
                "use 0 to keep everything, or 1 to 36500 days",
            ));
        }
        let mut tx = Db::new(self.db.clone()).begin();
        set_settings(&mut tx, &[(RETENTION_KEY, Some(&days.to_string()))]).await?;
        tx.commit().await
    }

    pub async fn purge_expired(&self) -> Result<u64> {
        let days = self.retention_days().await?;
        if days == 0 {
            return Ok(0);
        }
        let mut tx = self.db.begin().await?;
        sqlx::query("SELECT set_config('acloud.audit_purge', 'on', true)")
            .execute(&mut *tx)
            .await?;
        let removed = sqlx::query("DELETE FROM audit_events WHERE at < $1")
            .bind(unix_now() - days * SECONDS_PER_DAY)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(removed.rows_affected())
    }
}

pub(crate) fn text_details(details: serde_json::Value) -> BTreeMap<String, String> {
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

fn clip(text: &str) -> String {
    text.chars().take(MAX_FIELD).collect()
}

fn scrub(details: BTreeMap<String, String>) -> BTreeMap<String, String> {
    details
        .into_iter()
        .take(MAX_DETAILS)
        .map(|(key, value)| {
            let lowered = key.to_lowercase();
            let value = if SECRET_WORDS.iter().any(|word| lowered.contains(word)) {
                "[redacted]".to_owned()
            } else {
                clip(&value)
            };
            (clip(&key), value)
        })
        .collect()
}
