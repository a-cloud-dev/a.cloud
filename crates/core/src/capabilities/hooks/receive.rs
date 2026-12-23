use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sqlx::PgConnection;

use super::signature::{self, Signature};
use super::{key_hash, unsealed};
use crate::capabilities::{Capabilities, CapabilityResult};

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
const WAITING: &str = "SELECT count(*) FROM plugin_work
    WHERE plugin_id = $1 AND kind = 'webhook' AND failed_at IS NULL";
const FORGET_OLD: &str = "DELETE FROM plugin_webhook_repeats WHERE key_hash = $1 AND at < $2";
const REMEMBER: &str = "INSERT INTO plugin_webhook_repeats (key_hash, body_hash, at)
    VALUES ($1, $2, $3) ON CONFLICT DO NOTHING";
const QUEUE: &str = "INSERT INTO plugin_work
        (scope, tenant, plugin_id, kind, name, payload, run_at, created_at)
    VALUES ($1, $2, $3, 'webhook', $4, $5, $6, $6)";

const MAX_WAITING: i64 = 1000;
const REMEMBERED_SECONDS: i64 = 7 * 24 * 60 * 60;
const MICROS: i64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookRefusal {
    Signature,
    Full,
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

impl Capabilities {
    pub async fn hook_at(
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

    pub async fn accept_hook(
        &self,
        hook: &Hook,
        header: Option<&str>,
        body: &[u8],
        now: i64,
    ) -> CapabilityResult<Result<(), HookRefusal>> {
        let secret = unsealed(self.vault()?, &hook.found.sealed)?;
        let signature = Signature::of(&hook.found.section["signature"]);
        let Some(repeat) =
            header.and_then(|sent| signature::verified(&signature, &secret, sent, body, now))
        else {
            return Ok(Err(HookRefusal::Signature));
        };
        let mut tx = self.db.begin().await?;
        let waiting: i64 = sqlx::query_scalar(WAITING)
            .bind(&hook.plugin)
            .fetch_one(&mut *tx)
            .await?;
        if waiting >= MAX_WAITING {
            return Ok(Err(HookRefusal::Full));
        }
        let is_new = match repeat.filter(|_| !hook.delivers_repeats()) {
            Some(body_hash) => remember(&mut tx, hook, &body_hash, now).await?,
            None => true,
        };
        if is_new {
            let payload = json!({"about": hook.found.about, "body": STANDARD.encode(body)});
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

async fn remember(
    tx: &mut PgConnection,
    hook: &Hook,
    body_hash: &str,
    now: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query(FORGET_OLD)
        .bind(&hook.found.key_hash)
        .bind(now - REMEMBERED_SECONDS)
        .execute(&mut *tx)
        .await?;
    let added = sqlx::query(REMEMBER)
        .bind(&hook.found.key_hash)
        .bind(body_hash)
        .bind(now)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    Ok(added == 1)
}
