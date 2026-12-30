use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sqlx::PgConnection;

use super::signature::{self, Signature};
use super::{Webhooks, key_hash};
use acloud_rights::Result as CapabilityResult;

const FIND: &str = "SELECT h.tenant, h.name, h.about, h.sealed, h.key_hash,
        m.manifest_json -> 'webhooks' -> h.name AS section
    FROM plugin_webhooks h
    JOIN plugin_component_scopes s ON s.scope = $1
    JOIN plugin_component_live_members m ON m.scope = s.scope
        AND m.generation = s.active_generation AND m.plugin_id = h.plugin_id
    JOIN plugin_component_grants g ON g.scope = s.scope AND g.plugin_id = h.plugin_id
        AND g.capability = 'acloud:platform/webhooks' AND g.resource = ''
    WHERE h.key_hash = $3 AND h.plugin_id = $2
      AND coalesce(m.manifest_json -> 'webhooks' ? h.name, false)";
const UNCHANGED: &str = "SELECT 1 FROM plugin_webhooks
    WHERE key_hash = $1 AND sealed = $2 FOR UPDATE";
const WAITING: &str = "SELECT count(*),
        count(*) FILTER (WHERE tenant = $2 AND name = $3 AND payload ->> 'about' = $4)
    FROM plugin_work
    WHERE plugin_id = $1 AND kind = 'webhook' AND failed_at IS NULL";
const FORGET_OLD: &str = "DELETE FROM plugin_webhook_repeats WHERE ctid = ANY(ARRAY(
        SELECT ctid FROM plugin_webhook_repeats WHERE key_hash = $1 AND at < $2 LIMIT $3))";
const REMEMBER: &str = "INSERT INTO plugin_webhook_repeats AS known (key_hash, body_hash, at)
    VALUES ($1, $2, $3)
    ON CONFLICT (key_hash, body_hash) DO UPDATE SET at = excluded.at WHERE known.at < $4";
const FORGOTTEN_AT_ONCE: i64 = 100;
const QUEUE: &str = "INSERT INTO plugin_work
        (scope, tenant, plugin_id, kind, name, payload, run_at, created_at)
    VALUES ($1, $2, $3, 'webhook', $4, $5, $6, $6)";

const MAX_WAITING: i64 = 1000;
const MAX_WAITING_OF_A_HOOK: i64 = 100;
const REMEMBERED_SECONDS: i64 = 90 * 24 * 60 * 60;
const MICROS: i64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookRefusal {
    Gone,
    Full,
}

pub struct Report<'a> {
    body: &'a [u8],
    repeat: Option<String>,
    now: i64,
}

#[derive(sqlx::FromRow)]
struct Found {
    tenant: String,
    name: String,
    about: String,
    sealed: String,
    key_hash: String,
    section: Value,
}

pub struct Hook {
    scope: String,
    plugin: String,
    found: Found,
}

impl Hook {
    pub fn header(&self) -> &str {
        self.found.section["signature"]["header"]
            .as_str()
            .unwrap_or_default()
    }

    fn delivers_repeats(&self) -> bool {
        self.found.section["repeats"] == "deliver"
    }
}

impl Webhooks {
    pub async fn find(
        &self,
        scope: &str,
        plugin: &str,
        key: &str,
    ) -> CapabilityResult<Option<Hook>> {
        let found: Option<Found> = sqlx::query_as(FIND)
            .bind(scope)
            .bind(plugin)
            .bind(key_hash(key))
            .fetch_optional(&self.db)
            .await?;
        Ok(found.map(|found| Hook {
            scope: scope.to_owned(),
            plugin: plugin.to_owned(),
            found,
        }))
    }

    pub fn verify<'a>(
        &self,
        hook: &Hook,
        header: Option<&str>,
        body: &'a [u8],
        now: i64,
    ) -> CapabilityResult<Option<Report<'a>>> {
        let secret = self.vault.open(&hook.found.sealed)?;
        let signature = Signature::of(&hook.found.section["signature"]);
        let repeat =
            header.and_then(|sent| signature::verified(&signature, &secret, sent, body, now));
        Ok(repeat.map(|repeat| Report { body, repeat, now }))
    }

    pub async fn accept(
        &self,
        hook: &Hook,
        report: Report<'_>,
    ) -> CapabilityResult<Result<(), HookRefusal>> {
        let mut tx = self.db.begin().await?;
        if let Some(refusal) = refusal(&mut tx, hook).await? {
            return Ok(Err(refusal));
        }
        let now = report.now;
        let is_new = match report.repeat.filter(|_| !hook.delivers_repeats()) {
            Some(body_hash) => remember(&mut tx, hook, &body_hash, now).await?,
            None => true,
        };
        if is_new {
            let body = STANDARD.encode(report.body);
            let payload = json!({"about": hook.found.about, "body": body});
            sqlx::query(QUEUE)
                .bind(&hook.scope)
                .bind(&hook.found.tenant)
                .bind(&hook.plugin)
                .bind(&hook.found.name)
                .bind(payload)
                .bind(now.saturating_mul(MICROS))
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(Ok(()))
    }
}

async fn refusal(tx: &mut PgConnection, hook: &Hook) -> Result<Option<HookRefusal>, sqlx::Error> {
    let unchanged = sqlx::query(UNCHANGED)
        .bind(&hook.found.key_hash)
        .bind(&hook.found.sealed)
        .fetch_optional(&mut *tx)
        .await?;
    if unchanged.is_none() {
        return Ok(Some(HookRefusal::Gone));
    }
    let (of_the_app, of_the_hook): (i64, i64) = sqlx::query_as(WAITING)
        .bind(&hook.plugin)
        .bind(&hook.found.tenant)
        .bind(&hook.found.name)
        .bind(&hook.found.about)
        .fetch_one(tx)
        .await?;
    let is_full = of_the_app >= MAX_WAITING || of_the_hook >= MAX_WAITING_OF_A_HOOK;
    Ok(is_full.then_some(HookRefusal::Full))
}

async fn remember(
    tx: &mut PgConnection,
    hook: &Hook,
    body_hash: &str,
    now: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query(FORGET_OLD)
        .bind(&hook.found.key_hash)
        .bind(now - REMEMBERED_SECONDS)
        .bind(FORGOTTEN_AT_ONCE)
        .execute(&mut *tx)
        .await?;
    let added = sqlx::query(REMEMBER)
        .bind(&hook.found.key_hash)
        .bind(body_hash)
        .bind(now)
        .bind(now - REMEMBERED_SECONDS)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    Ok(added == 1)
}
