use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sqlx::PgConnection;

use super::schedule::next_run;
use crate::capabilities::{Capabilities, CapabilityResult, audit};

const FAN_OUT: &str = include_str!("../../../sql/plugins/work_fan_out.sql");
const DECLARED_SCHEDULES: &str = include_str!("../../../sql/plugins/work_schedules.sql");
const CLAIM: &str = include_str!("../../../sql/plugins/work_claim.sql");

const DROP_UNDECLARED: &str = "DELETE FROM plugin_job_schedules s
    WHERE s.scope = $1 AND NOT EXISTS (
        SELECT 1 FROM unnest($2::text[], $3::text[]) AS kept (plugin_id, name)
        WHERE (kept.plugin_id, kept.name) = (s.plugin_id, s.name))";
const DUE: &str = "SELECT next_at, schedule FROM plugin_job_schedules
    WHERE scope = $1 AND plugin_id = $2 AND name = $3 FOR UPDATE";
const SET_SCHEDULE: &str =
    "INSERT INTO plugin_job_schedules (scope, plugin_id, name, schedule, next_at)
    VALUES ($1, $2, $3, $4, $5)
    ON CONFLICT (scope, plugin_id, name)
    DO UPDATE SET schedule = excluded.schedule, next_at = excluded.next_at";
const PUT: &str = "SELECT acloud_plugin_host.put($1, $2, $3, $4)";
const DONE: &str = "DELETE FROM plugin_work WHERE id = $1";
const SUPERSEDED: &str = "DELETE FROM plugin_work old WHERE old.id = $1 AND EXISTS (
    SELECT 1 FROM plugin_work newer
    WHERE (newer.scope, newer.tenant, newer.plugin_id, newer.kind, newer.name, newer.job_key)
          = (old.scope, old.tenant, old.plugin_id, old.kind, old.name, old.job_key)
      AND newer.id <> old.id AND newer.claimed_until IS NULL AND newer.failed_at IS NULL)";
const RETRY: &str = "UPDATE plugin_work
    SET claimed_until = NULL, run_at = $2, error = left($3, 500) WHERE id = $1";
const GIVE_UP: &str = "UPDATE plugin_work
    SET claimed_until = NULL, failed_at = $2, error = left($3, 500),
        payload = CASE kind WHEN 'webhook' THEN '{}'::jsonb ELSE payload END
    WHERE id = $1";

const MAX_ATTEMPTS: i32 = 10;
const FIRST_PAUSE: i64 = 30;
const LONGEST_PAUSE: i64 = 3600;
const LEASE: i64 = 120;
const MICROS: i64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    Event {
        id: String,
        source: String,
        subject_kind: String,
        subject_id: String,
        at: i64,
    },
    Alarm(Alarm),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alarm {
    pub id: String,
    pub person: String,
    pub collection: String,
    pub uid: String,
    pub title: String,
    pub start: i64,
    pub fires: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct Claim<'a> {
    pub now: i64,
    pub running: &'a BTreeMap<String, i64>,
    pub per_plugin: i64,
    pub limit: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub id: i64,
    pub scope: String,
    pub tenant: String,
    pub plugin: String,
    pub name: String,
    pub attempt: u32,
    pub work: Work,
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
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn alarm(payload: &Value) -> Alarm {
    let found = &payload["alarm"];
    Alarm {
        id: text(&payload["id"]),
        person: text(&found["person"]),
        collection: text(&payload["subject"]["id"]),
        uid: text(&found["uid"]),
        title: text(&found["title"]),
        start: found["start"].as_i64().unwrap_or_default(),
        fires: found["fires"].as_i64().unwrap_or_default(),
    }
}

fn delivery(scope: &str, row: Claimed) -> Delivery {
    let payload = &row.payload;
    let is_alarm = payload["source"] == "platform" && row.name == "collection.alarm";
    let work = if row.kind == "event" && is_alarm {
        Work::Alarm(alarm(payload))
    } else if row.kind == "event" {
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

impl Capabilities {
    pub async fn prepare_work(&self, scope: &str, now: i64) -> CapabilityResult<()> {
        sqlx::query(FAN_OUT).bind(scope).execute(&self.db).await?;
        self.index_waiting(scope).await?;
        self.watch_files(scope, now).await;
        self.drop_abandoned_blobs(now.div_euclid(MICROS)).await?;
        self.drop_unused_openings(now.div_euclid(MICROS)).await?;
        let declared: Vec<(String, String, String)> = sqlx::query_as(DECLARED_SCHEDULES)
            .bind(scope)
            .fetch_all(&self.db)
            .await?;
        let plugins: Vec<&str> = declared.iter().map(|one| one.0.as_str()).collect();
        let names: Vec<&str> = declared.iter().map(|one| one.1.as_str()).collect();
        let mut tx = self.db.begin().await?;
        sqlx::query(DROP_UNDECLARED)
            .bind(scope)
            .bind(plugins)
            .bind(names)
            .execute(&mut *tx)
            .await?;
        for (plugin, name, schedule) in &declared {
            run_schedule(&mut tx, scope, (plugin, name, schedule), now).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn claim_work(
        &self,
        scope: &str,
        claim: Claim<'_>,
    ) -> CapabilityResult<Vec<Delivery>> {
        let (plugins, running): (Vec<&str>, Vec<i64>) = claim
            .running
            .iter()
            .map(|(plugin, count)| (plugin.as_str(), *count))
            .unzip();
        loop {
            let rows: Vec<Claimed> = sqlx::query_as(CLAIM)
                .bind(scope)
                .bind(claim.now)
                .bind(claim.now + LEASE * MICROS)
                .bind(claim.limit)
                .bind(&plugins)
                .bind(&running)
                .bind(claim.per_plugin)
                .fetch_all(&self.db)
                .await?;
            let is_empty = rows.is_empty();
            let found = rows.into_iter().map(|row| delivery(scope, row)).collect();
            let seconds = claim.now.div_euclid(MICROS);
            let kept = self.keep_wanted_alarms(found, seconds).await?;
            if is_empty || !kept.is_empty() {
                return Ok(kept);
            }
        }
    }

    pub async fn work_done(&self, delivery: &Delivery) -> CapabilityResult<()> {
        sqlx::query(DONE)
            .bind(delivery.id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn work_failed(
        &self,
        delivery: &Delivery,
        reason: &str,
        now: i64,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        let replaced = sqlx::query(SUPERSEDED)
            .bind(delivery.id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        let is_over = delivery.attempt >= MAX_ATTEMPTS.unsigned_abs();
        if replaced == 0 {
            let (statement, at) = if is_over {
                (GIVE_UP, now)
            } else {
                (RETRY, now + pause(delivery.attempt) * MICROS)
            };
            sqlx::query(statement)
                .bind(delivery.id)
                .bind(at)
                .bind(reason)
                .execute(&mut *tx)
                .await?;
        }
        if replaced == 0 && is_over {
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
