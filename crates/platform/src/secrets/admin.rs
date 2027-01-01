use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::json;
use sqlx::PgConnection;

use super::signing::long_enough;
use super::{Secrets, checked_value, of_another};
use crate::webhooks::same;
use acloud_apps::door::enter;
use acloud_people::By;
use acloud_rights::audit::record_by;
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};

const SENT_TO: &str = "SELECT name, host FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name = ANY($3)";
const HELD: &str = "SELECT host, sealed FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3 AND person_id IS NULL FOR UPDATE";
const KEPT_FOR: &str = "SELECT plugin_id AS app, name, host FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = ANY($2)";
const IS_SIGNING: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_artifacts
    WHERE plugin_id = $1 AND coalesce(manifest_json -> 'signing' ? $2, false)
      AND NOT coalesce(manifest_json -> 'signing' -> $2 ? 'kind', false))";
const IS_DECLARED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_artifacts
    WHERE plugin_id = $1 AND coalesce(manifest_json -> 'secrets' ? $2, false)
      AND (coalesce(manifest_json -> 'capabilities' -> 'http' ? $3, false)
        OR EXISTS (SELECT 1 FROM plugin_servers v
            WHERE v.tenant = $4 AND v.plugin_id = $1
              AND $3 = CASE v.port WHEN 443 THEN v.host ELSE v.host || ':' || v.port END)))";
const KEEP: &str =
    "INSERT INTO plugin_secrets AS found (tenant, plugin_id, name, sealed, host, updated_at)
    VALUES ($1, $2, $3, $4, $5, (extract(epoch FROM clock_timestamp()) * 1000000)::bigint)
    ON CONFLICT (tenant, plugin_id, name) DO UPDATE SET sealed = excluded.sealed,
        host = excluded.host, updated_at = excluded.updated_at
        WHERE found.person_id IS NULL";
const FORGET: &str = "DELETE FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3";

pub struct NewSecret {
    pub value: String,
    pub host: String,
}

impl fmt::Debug for NewSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "NewSecret(.., {})", self.host)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, sqlx::FromRow)]
pub struct KeptSecret {
    pub app: String,
    pub name: String,
    pub host: String,
}

pub async fn kept_for(
    c: &mut PgConnection,
    tenant: &str,
    apps: &[&str],
) -> acloud_base::Result<BTreeSet<KeptSecret>> {
    let rows: Vec<KeptSecret> = sqlx::query_as(KEPT_FOR)
        .bind(tenant)
        .bind(apps)
        .fetch_all(c)
        .await?;
    Ok(rows.into_iter().collect())
}

pub async fn hosts_of(
    c: &mut PgConnection,
    (tenant, plugin): (&str, &str),
    names: &[&str],
) -> acloud_base::Result<BTreeMap<String, String>> {
    let rows: Vec<(String, String)> = sqlx::query_as(SENT_TO)
        .bind(tenant)
        .bind(plugin)
        .bind(names)
        .fetch_all(c)
        .await?;
    Ok(rows.into_iter().collect())
}

impl Secrets {
    pub(super) async fn holds(
        &self,
        c: &mut PgConnection,
        (tenant, plugin, name): (&str, &str, &str),
        new: &NewSecret,
    ) -> acloud_base::Result<bool> {
        let held: Option<(String, String)> = sqlx::query_as(HELD)
            .bind(tenant)
            .bind(plugin)
            .bind(name)
            .fetch_optional(c)
            .await?;
        let held = held.filter(|(host, _)| *host == new.host);
        let held = held.and_then(|(_, sealed)| self.vault.open(&sealed).ok());
        Ok(held.is_some_and(|value| same(&value, &new.value)))
    }

    pub async fn administer(
        &self,
        at: (&str, &str, &str),
        new: Option<&NewSecret>,
        by: &By<'_>,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        self.administer_on(&mut tx, at, new, by).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn administer_on(
        &self,
        tx: &mut PgConnection,
        (tenant, plugin, name): (&str, &str, &str),
        new: Option<&NewSecret>,
        by: &By<'_>,
    ) -> CapabilityResult<()> {
        let sealed = new.map(|new| self.sealed_new(new)).transpose()?;
        let entered = enter(tx, plugin, by).await?;
        let by = entered.by();
        let (action, host) = match new.zip(sealed) {
            Some((new, sealed)) => {
                let host = new.host.as_str();
                require_declared(tx, (tenant, plugin, name), host).await?;
                entered.require_approval(|| format!("{name} {host}").trim().to_owned())?;
                if self.holds(tx, (tenant, plugin, name), new).await? {
                    return Ok(());
                }
                keep(tx, (tenant, plugin, name), (sealed, host)).await?;
                ("component.secret.set", Some(host))
            }
            None => {
                sqlx::query(FORGET)
                    .bind(tenant)
                    .bind(plugin)
                    .bind(name)
                    .execute(&mut *tx)
                    .await?;
                ("component.secret.remove", None)
            }
        };
        let details = json!({ "scope": tenant, "name": name, "host": host });
        record_by(tx, by, action, plugin, details).await?;
        Ok(())
    }

    fn sealed_new(&self, new: &NewSecret) -> CapabilityResult<String> {
        if new.host.is_empty() {
            long_enough(&new.value)?;
        }
        self.vault.seal(checked_value(&new.value)?)
    }
}

async fn keep(
    tx: &mut PgConnection,
    (tenant, plugin, name): (&str, &str, &str),
    (sealed, host): (String, &str),
) -> CapabilityResult<()> {
    let kept = sqlx::query(KEEP)
        .bind(tenant)
        .bind(plugin)
        .bind(name)
        .bind(sealed)
        .bind(host)
        .execute(tx)
        .await?;
    if kept.rows_affected() == 0 {
        return Err(of_another());
    }
    Ok(())
}

async fn require_declared(
    tx: &mut PgConnection,
    (tenant, plugin, name): (&str, &str, &str),
    host: &str,
) -> CapabilityResult<()> {
    let is_declared: bool = if host.is_empty() {
        sqlx::query_scalar(IS_SIGNING)
            .bind(plugin)
            .bind(name)
            .fetch_one(&mut *tx)
            .await?
    } else {
        sqlx::query_scalar(IS_DECLARED)
            .bind(plugin)
            .bind(name)
            .bind(host)
            .bind(tenant)
            .fetch_one(&mut *tx)
            .await?
    };
    if is_declared {
        Ok(())
    } else {
        Err(CapabilityError::Invalid(
            "the app does not name this secret and address".into(),
        ))
    }
}
