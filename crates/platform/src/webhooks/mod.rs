mod receive;
mod signature;
pub(crate) mod wire;

pub use receive::{Hook, HookRefusal, Report};
pub(crate) use signature::same;

use std::sync::Arc;

use sqlx::{PgConnection, PgPool};

use crate::secrets::{Vault, checked_value};
use acloud_base::secret::{digest, random_token, unix_now};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

const DECLARED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_live_members m
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND coalesce(m.manifest_json -> 'webhooks' ? $5, false))";
const COUNT_OTHERS: &str = "SELECT count(*) FROM plugin_webhooks
    WHERE tenant = $1 AND plugin_id = $2 AND (name, about) <> ($3, $4)";
const OPEN: &str = "INSERT INTO plugin_webhooks
        (tenant, plugin_id, name, about, key_hash, sealed, created_at)
    VALUES ($1, $2, $3, $4, $5, $6, $7)
    ON CONFLICT (tenant, plugin_id, name, about)
    DO UPDATE SET key_hash = excluded.key_hash, sealed = excluded.sealed,
        created_at = excluded.created_at";
const SET_SECRET: &str = "UPDATE plugin_webhooks SET sealed = $5
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3 AND about = $4";
const CLOSE: &str = "DELETE FROM plugin_webhooks
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3 AND about = $4";
const FORGET_WAITING: &str = "DELETE FROM plugin_work
    WHERE tenant = $1 AND plugin_id = $2 AND kind = 'webhook' AND name = $3
      AND payload ->> 'about' = $4";

const KEY_LENGTH: usize = 26;
const SECRET_LENGTH: usize = 43;
pub const MAX_REPORT_BYTES: usize = 1024 * 1024;
const MAX_ABOUT: usize = 200;
const MAX_HOOKS: i64 = 1000;

pub struct OpenedHook {
    pub url: String,
    pub secret: String,
}

fn key_hash(key: &str) -> String {
    hex::encode(digest(key))
}

fn about_checked(about: &str) -> CapabilityResult<&str> {
    let is_sound =
        !about.is_empty() && about.len() <= MAX_ABOUT && !about.chars().any(char::is_control);
    if is_sound {
        Ok(about)
    } else {
        Err(CapabilityError::Invalid(
            "what a webhook is about is one line of at most 200 bytes".into(),
        ))
    }
}

async fn forget_waiting(
    tx: &mut PgConnection,
    (tenant, plugin): (&str, &str),
    (name, about): (&str, &str),
) -> Result<(), sqlx::Error> {
    sqlx::query(FORGET_WAITING)
        .bind(tenant)
        .bind(plugin)
        .bind(name)
        .bind(about)
        .execute(tx)
        .await?;
    Ok(())
}

#[derive(Clone)]
pub struct Webhooks {
    pub(crate) db: PgPool,
    pub(crate) vault: Vault,
    pub(crate) public_url: Arc<str>,
}

impl Webhooks {
    async fn require_declared(&self, by: &Invocation, name: &str) -> CapabilityResult<()> {
        let is_declared: bool = sqlx::query_scalar(DECLARED)
            .bind(&by.scope)
            .bind(by.generation)
            .bind(&by.plugin)
            .bind(&by.digest)
            .bind(name)
            .fetch_one(&self.db)
            .await?;
        if is_declared {
            Ok(())
        } else {
            Err(CapabilityError::Invalid(format!(
                "the manifest names no webhook {name}"
            )))
        }
    }

    pub async fn open(
        &self,
        by: &Invocation,
        name: &str,
        about: &str,
    ) -> CapabilityResult<OpenedHook> {
        self.require_declared(by, name).await?;
        let about = about_checked(about)?;
        let others: i64 = sqlx::query_scalar(COUNT_OTHERS)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(name)
            .bind(about)
            .fetch_one(&self.db)
            .await?;
        if others >= MAX_HOOKS {
            return Err(CapabilityError::Limit("1000 webhooks at most".into()));
        }
        let key = random_token(KEY_LENGTH);
        let secret = random_token(SECRET_LENGTH);
        let mut tx = self.db.begin().await?;
        sqlx::query(OPEN)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(name)
            .bind(about)
            .bind(key_hash(&key))
            .bind(self.vault.seal(&secret)?)
            .bind(unix_now())
            .execute(&mut *tx)
            .await?;
        forget_waiting(&mut tx, (&by.tenant, &by.plugin), (name, about)).await?;
        tx.commit().await?;
        Ok(OpenedHook {
            url: format!("{}/hooks/{}/{key}", self.public_url, by.plugin),
            secret,
        })
    }

    pub async fn set_secret(
        &self,
        by: &Invocation,
        name: &str,
        about: &str,
        secret: &str,
    ) -> CapabilityResult<()> {
        self.require_declared(by, name).await?;
        let sealed = self.vault.seal(checked_value(secret)?)?;
        let mut tx = self.db.begin().await?;
        let changed = sqlx::query(SET_SECRET)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(name)
            .bind(about)
            .bind(sealed)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if changed == 0 {
            return Err(CapabilityError::NotFound);
        }
        forget_waiting(&mut tx, (&by.tenant, &by.plugin), (name, about)).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn close(&self, by: &Invocation, name: &str, about: &str) -> CapabilityResult<()> {
        self.require_declared(by, name).await?;
        let mut tx = self.db.begin().await?;
        sqlx::query(CLOSE)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(name)
            .bind(about)
            .execute(&mut *tx)
            .await?;
        forget_waiting(&mut tx, (&by.tenant, &by.plugin), (name, about)).await?;
        tx.commit().await?;
        Ok(())
    }
}
