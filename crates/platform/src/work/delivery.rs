use std::collections::BTreeMap;
use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sqlx::PgConnection;

use super::WorkQueue;
use super::fetches::{Fetches, HELP_AFTER};
use super::rest::NextWork;
use super::schedule::next_run;
use acloud_rights::resources::HeldFor;
use acloud_rights::{Result as CapabilityResult, audit};

const FAN_OUT: &str = include_str!("../../sql/work_fan_out.sql");
const CHANGED_SCHEDULES: &str = include_str!("../../sql/work_schedules.sql");
const CLAIM: &str = include_str!("../../sql/work_claim.sql");
static NEXT: LazyLock<String> = LazyLock::new(|| {
    include_str!("../../sql/work_next.sql").replace(
        "{{listening}}",
        include_str!("../../sql/file_watch_listening.sql"),
    )
});

const DROP_SCHEDULE: &str = "DELETE FROM plugin_job_schedules
    WHERE (scope, plugin_id, name) = ($1, $2, $3)";
const DUE: &str = "SELECT next_at, schedule FROM plugin_job_schedules
    WHERE scope = $1 AND plugin_id = $2 AND name = $3 FOR UPDATE";
const SET_SCHEDULE: &str =
    "INSERT INTO plugin_job_schedules (scope, plugin_id, name, schedule, next_at)
    VALUES ($1, $2, $3, $4, $5)
    ON CONFLICT (scope, plugin_id, name)
    DO UPDATE SET schedule = excluded.schedule, next_at = excluded.next_at";
const PUT: &str = "SELECT acloud_plugin_host.put($1, $2, $3, $4)";
const DONE: &str = "DELETE FROM plugin_work
    WHERE id = $1 AND attempts = $2 AND claimed_until IS NOT NULL";
const TOLD_OF_A_FAREWELL: &str = "DELETE FROM plugin_work
    WHERE id = $1 AND attempts = $2 AND claimed_until IS NOT NULL
    RETURNING tenant, plugin_id, (payload -> 'subject' ->> 'id')::bigint AS person,
        coalesce((payload ->> 'full_at')::bigint, 0) >= $2 AS is_full";
const SUPERSEDED: &str = "DELETE FROM plugin_work old
    WHERE old.id = $1 AND old.attempts = $2 AND old.claimed_until IS NOT NULL AND EXISTS (
    SELECT 1 FROM plugin_work newer
    WHERE (newer.scope, newer.tenant, newer.plugin_id, newer.kind, newer.name, newer.job_key)
          = (old.scope, old.tenant, old.plugin_id, old.kind, old.name, old.job_key)
      AND (old.kind <> 'job' OR newer.agent_key IS NOT DISTINCT FROM old.agent_key)
      AND newer.id <> old.id AND newer.claimed_until IS NULL AND newer.failed_at IS NULL)";
const RELEASE: &str = "UPDATE plugin_work SET claimed_until = 0, claimed_by = NULL
    WHERE claimed_by = ANY($1) AND claimed_until IS NOT NULL AND failed_at IS NULL";
const RETRY: &str = "UPDATE plugin_work
    SET claimed_until = NULL, claimed_by = NULL, run_at = $2, error = left($3, 500)
    WHERE id = $1 AND attempts = $4 AND claimed_until IS NOT NULL";
const GIVE_UP: &str = "UPDATE plugin_work
    SET claimed_until = NULL, claimed_by = NULL, failed_at = $2, error = left($3, 500),
        payload = CASE kind WHEN 'webhook' THEN '{}'::jsonb ELSE payload END
    WHERE id = $1 AND attempts = $4 AND claimed_until IS NOT NULL";

const MAX_ATTEMPTS: i32 = 10;
const FIRST_PAUSE: i64 = 30;
const LONGEST_PAUSE: i64 = 3600;
const LEASE: i64 = 120;
pub(super) const MICROS: i64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    Event {
        id: String,
        source: String,
        subject_kind: String,
        subject_id: String,
        at: i64,
    },
    Job {
        input: String,
    },
    Webhook {
        about: String,
        body: Vec<u8>,
    },
    Source {
        after: Option<String>,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct Claim<'a> {
    pub by: &'a str,
    pub now: i64,
    pub running: &'a BTreeMap<String, i64>,
    pub per_plugin: i64,
    pub limit: i64,
    pub helped: &'a [String],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub id: i64,
    pub scope: String,
    pub tenant: String,
    pub plugin: String,
    pub name: String,
    pub attempt: u32,
    pub agent_key: Option<i64>,
    pub work: Work,
}

impl Delivery {
    fn is_farewell(&self) -> bool {
        self.name == "person.removed"
            && matches!(&self.work, Work::Event { source, .. } if source == "platform")
    }
}

#[derive(sqlx::FromRow)]
struct Farewell {
    #[sqlx(flatten)]
    of: HeldFor,
    is_full: bool,
}

#[derive(sqlx::FromRow)]
struct Claimed {
    id: i64,
    tenant: String,
    plugin_id: String,
    kind: String,
    name: String,
    payload: Value,
    attempts: i32,
    agent_key: Option<i64>,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn delivery(scope: &str, row: Claimed) -> Delivery {
    let payload = &row.payload;
    let work = if row.kind == "event" {
        Work::Event {
            id: text(&payload["id"]),
            source: text(&payload["source"]),
            subject_kind: text(&payload["subject"]["kind"]),
            subject_id: text(&payload["subject"]["id"]),
            at: payload["at"].as_i64().unwrap_or_default(),
        }
    } else if row.kind == "webhook" {
        Work::Webhook {
            about: text(&payload["about"]),
            body: STANDARD.decode(text(&payload["body"])).unwrap_or_default(),
        }
    } else if row.kind == "source" {
        Work::Source {
            after: payload["after"].as_str().map(str::to_owned),
        }
    } else {
        Work::Job {
            input: text(&payload["input"]),
        }
    };
    Delivery {
        id: row.id,
        scope: scope.to_owned(),
        tenant: row.tenant,
        plugin: row.plugin_id,
        name: row.name,
        attempt: u32::try_from(row.attempts).unwrap_or(u32::MAX),
        agent_key: row.agent_key,
        work,
    }
}

fn pause(attempt: u32) -> i64 {
    let doubled = FIRST_PAUSE.saturating_mul(1 << attempt.saturating_sub(1).min(20));
    doubled.min(LONGEST_PAUSE)
}

async fn run_schedule(
    tx: &mut PgConnection,
    scope: &str,
    (plugin, name, schedule): (&str, &str, &str),
    now: i64,
) -> Result<(), sqlx::Error> {
    let found: Option<(i64, String)> = sqlx::query_as(DUE)
        .bind(scope)
        .bind(plugin)
        .bind(name)
        .fetch_optional(&mut *tx)
        .await?;
    let current = found.filter(|(_, known)| known == schedule);
    if current.as_ref().is_some_and(|(next_at, _)| *next_at > now) {
        return Ok(());
    }
    let Some(next_at) = next_run(schedule, now) else {
        return Ok(());
    };
    if current.is_some() {
        let effect = json!([{"kind": "job", "name": name, "key": "", "payload": {"input": ""}}]);
        sqlx::query(PUT)
            .bind(plugin)
            .bind(scope)
            .bind(scope)
            .bind(effect)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(SET_SCHEDULE)
        .bind(scope)
        .bind(plugin)
        .bind(name)
        .bind(schedule)
        .bind(next_at)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

async fn drop_schedule(
    tx: &mut PgConnection,
    (scope, plugin, name): (&str, &str, &str),
) -> Result<(), sqlx::Error> {
    sqlx::query(DROP_SCHEDULE)
        .bind(scope)
        .bind(plugin)
        .bind(name)
        .execute(tx)
        .await?;
    Ok(())
}

impl WorkQueue {
    pub async fn fan_out(&self, scope: &str) -> CapabilityResult<()> {
        sqlx::query(FAN_OUT).bind(scope).execute(&self.db).await?;
        Ok(())
    }

    pub(crate) async fn run_schedules(&self, scope: &str, now: i64) -> CapabilityResult<()> {
        let changed: Vec<(String, String, Option<String>)> = sqlx::query_as(CHANGED_SCHEDULES)
            .bind(scope)
            .bind(now)
            .fetch_all(&self.db)
            .await?;
        if changed.is_empty() {
            return Ok(());
        }
        let mut tx = self.db.begin().await?;
        for (plugin, name, declared) in &changed {
            match declared {
                Some(schedule) => {
                    run_schedule(&mut tx, scope, (plugin, name, schedule), now).await?;
                }
                None => drop_schedule(&mut tx, (scope, plugin, name)).await?,
            }
        }
        tx.commit().await?;
        Ok(())
    }

    pub(super) async fn next(
        &self,
        scope: &str,
        now: i64,
        fetches: &Fetches,
    ) -> CapabilityResult<NextWork> {
        Ok(sqlx::query_as(NEXT.as_str())
            .bind(scope)
            .bind(now)
            .bind(fetches.all_others)
            .bind(&fetches.except)
            .bind(&fetches.helped)
            .bind(HELP_AFTER)
            .fetch_one(&self.db)
            .await?)
    }

    pub async fn claim(&self, scope: &str, claim: Claim<'_>) -> CapabilityResult<Vec<Delivery>> {
        let (plugins, running): (Vec<&str>, Vec<i64>) = claim
            .running
            .iter()
            .map(|(plugin, count)| (plugin.as_str(), *count))
            .unzip();
        let rows: Vec<Claimed> = sqlx::query_as(CLAIM)
            .bind(scope)
            .bind(claim.now)
            .bind(claim.now + LEASE * MICROS)
            .bind(claim.limit)
            .bind(&plugins)
            .bind(&running)
            .bind(claim.per_plugin)
            .bind(claim.by)
            .bind(claim.helped)
            .bind(claim.now - HELP_AFTER)
            .fetch_all(&self.db)
            .await?;
        Ok(rows.into_iter().map(|row| delivery(scope, row)).collect())
    }

    pub async fn release(&self, gone: &[String]) -> CapabilityResult<u64> {
        let released = sqlx::query(RELEASE).bind(gone).execute(&self.db).await?;
        Ok(released.rows_affected())
    }

    pub async fn done(&self, delivery: &Delivery) -> CapabilityResult<()> {
        if delivery.is_farewell() {
            return self.farewell_done(delivery).await;
        }
        sqlx::query(DONE)
            .bind(delivery.id)
            .bind(i64::from(delivery.attempt))
            .execute(&self.db)
            .await?;
        Ok(())
    }

    async fn farewell_done(&self, delivery: &Delivery) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        let told: Option<Farewell> = sqlx::query_as(TOLD_OF_A_FAREWELL)
            .bind(delivery.id)
            .bind(i64::from(delivery.attempt))
            .fetch_optional(&mut *tx)
            .await?;
        if let Some(told) = told.filter(|told| !told.is_full) {
            told.of.answered(&mut tx).await?;
        }
        Ok(tx.commit().await?)
    }

    pub async fn failed(
        &self,
        delivery: &Delivery,
        reason: &str,
        now: i64,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        let attempt = i64::from(delivery.attempt);
        let replaced = sqlx::query(SUPERSEDED)
            .bind(delivery.id)
            .bind(attempt)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        let is_over = delivery.attempt >= MAX_ATTEMPTS.unsigned_abs();
        let mut is_given_up = false;
        if replaced == 0 {
            let (statement, at) = if is_over {
                (GIVE_UP, now)
            } else {
                (RETRY, now + pause(delivery.attempt) * MICROS)
            };
            let changed = sqlx::query(statement)
                .bind(delivery.id)
                .bind(at)
                .bind(reason)
                .bind(attempt)
                .execute(&mut *tx)
                .await?;
            is_given_up = is_over && changed.rows_affected() > 0;
        }
        if is_given_up {
            let details = json!({"name": delivery.name, "error": reason});
            audit::record(
                &mut tx,
                None,
                "component.work_failed",
                &delivery.plugin,
                details,
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
