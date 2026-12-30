use std::collections::BTreeMap;
use std::fmt;

use serde_json::json;
use sqlx::PgConnection;

use super::signing::long_enough;
use super::{Secrets, checked_value, of_another};
use acloud_apps::door::enter;
use acloud_people::By;
use acloud_rights::audit::record_by;
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};

const SENT_TO: &str = "SELECT name, host FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name = ANY($3)";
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
    pub async fn administer(
        &self,
        (tenant, plugin, name): (&str, &str, &str),
        new: Option<&NewSecret>,
        by: &By<'_>,
    ) -> CapabilityResult<()> {
        let sealed = match new {
            Some(new) if new.host.is_empty() => {
                long_enough(&new.value)?;
                Some((self.vault.seal(checked_value(&new.value)?)?, ""))
            }
            Some(new) => Some((
                self.vault.seal(checked_value(&new.value)?)?,
                new.host.as_str(),
            )),
            None => None,
        };
        let mut tx = self.db.begin().await?;
        let entered = enter(&mut tx, plugin, by).await?;
        let by = entered.by();
        let (action, host) = match sealed {
            Some((sealed, host)) => {
                require_declared(&mut tx, (tenant, plugin, name), host).await?;
                let sent_to = hosts_of(&mut tx, (tenant, plugin), &[name]).await?;
                if sent_to.get(name).map(String::as_str) != Some(host) {
                    entered.require_approval(|| format!("{name} {host}").trim().to_owned())?;
                }
                let kept = sqlx::query(KEEP)
                    .bind(tenant)
                    .bind(plugin)
                    .bind(name)
                    .bind(sealed)
                    .bind(host)
                    .execute(&mut *tx)
                    .await?;
                if kept.rows_affected() == 0 {
                    return Err(of_another());
                }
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
        record_by(&mut tx, by, action, plugin, details).await?;
        tx.commit().await?;
        Ok(())
    }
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
