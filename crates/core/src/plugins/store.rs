use serde_json::Value;

use crate::error::{Error, Result};
use crate::events::{CHANNEL_ACCESS_CHANGED, CHANNEL_PLUGINS_CHANGED};
use crate::secret::unix_now;

use super::Plugins;
use super::model::{
    InstalledPlugin, NewInstalledPlugin, PluginConfigEntry, PluginGrant, PluginRegistry,
};

fn validate_grants(declared_scopes: &[String], confirmed_scopes: Option<&[String]>) -> Result<()> {
    if confirmed_scopes
        .is_some_and(|scopes| scopes.iter().any(|scope| !declared_scopes.contains(scope)))
    {
        return Err(Error::invalid(
            "scopes",
            "a granted scope is not declared by the package",
        ));
    }
    if let Some(scopes) = confirmed_scopes {
        let unique: std::collections::BTreeSet<_> = scopes.iter().collect();
        if unique.len() != scopes.len() {
            return Err(Error::invalid("scopes", "duplicate granted scope"));
        }
    }
    Ok(())
}

async fn save_package(
    tx: &mut sqlx::PgConnection,
    plugin: &NewInstalledPlugin,
    now: i64,
) -> Result<InstalledPlugin> {
    let status = if plugin.enabled { "active" } else { "disabled" };
    let row = sqlx::query_as::<_, InstalledPlugin>(
        "INSERT INTO plugins \
             (id, version, source_registry_id, runtime, manifest_json, package_blob_hash, \
              package_sha256, enabled, status, last_error, installed_by, installed_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NULL, $10, $11, $11) \
             ON CONFLICT (id) DO UPDATE SET \
                 version = excluded.version, \
                 source_registry_id = excluded.source_registry_id, \
                 runtime = excluded.runtime, \
                 manifest_json = excluded.manifest_json, \
                 package_blob_hash = excluded.package_blob_hash, \
                 package_sha256 = excluded.package_sha256, \
                 last_error = NULL, \
                 updated_at = excluded.updated_at \
             RETURNING id, version, source_registry_id, runtime, manifest_json, \
                       package_blob_hash, package_sha256, enabled, status, last_error, \
                       installed_by, installed_at, updated_at",
    )
    .bind(&plugin.id)
    .bind(&plugin.version)
    .bind(&plugin.source_registry_id)
    .bind(&plugin.runtime)
    .bind(&plugin.manifest_json)
    .bind(&plugin.package_blob_hash)
    .bind(&plugin.package_sha256)
    .bind(plugin.enabled)
    .bind(status)
    .bind(plugin.installed_by)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    Ok(row)
}

impl Plugins {
    pub async fn list_registries(&self) -> Result<Vec<PluginRegistry>> {
        let rows = sqlx::query_as::<_, PluginRegistry>(
            "SELECT id, name, url, public_key_ed25519, enabled, etag, cached_index_json, synced_at \
             FROM plugin_registries ORDER BY name ASC",
        )
        .fetch_all(&self.db)
        .await?;
        Ok(rows)
    }

    pub async fn upsert_registry(&self, registry: &PluginRegistry) -> Result<PluginRegistry> {
        let row = sqlx::query_as::<_, PluginRegistry>(
            "INSERT INTO plugin_registries \
             (id, name, url, public_key_ed25519, enabled, etag, cached_index_json, synced_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
             ON CONFLICT (id) DO UPDATE SET \
                 name = excluded.name, \
                 url = excluded.url, \
                 public_key_ed25519 = excluded.public_key_ed25519, \
                 enabled = excluded.enabled \
             RETURNING id, name, url, public_key_ed25519, enabled, etag, cached_index_json, synced_at",
        )
        .bind(&registry.id)
        .bind(&registry.name)
        .bind(&registry.url)
        .bind(&registry.public_key_ed25519)
        .bind(registry.enabled)
        .bind(&registry.etag)
        .bind(&registry.cached_index_json)
        .bind(registry.synced_at)
        .fetch_one(&self.db)
        .await?;
        Ok(row)
    }

    pub async fn update_registry_cache(
        &self,
        id: &str,
        etag: &str,
        index_json: &Value,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE plugin_registries \
             SET etag = $2, cached_index_json = $3, synced_at = $4 \
             WHERE id = $1",
        )
        .bind(id)
        .bind(etag)
        .bind(index_json)
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn list_plugins(&self) -> Result<Vec<InstalledPlugin>> {
        let rows = sqlx::query_as::<_, InstalledPlugin>(
            "SELECT id, version, source_registry_id, runtime, manifest_json, \
                    package_blob_hash, package_sha256, enabled, status, last_error, \
                    installed_by, installed_at, updated_at \
             FROM plugins ORDER BY id ASC",
        )
        .fetch_all(&self.db)
        .await?;
        Ok(rows)
    }

    pub async fn get_plugin(&self, id: &str) -> Result<Option<InstalledPlugin>> {
        let row = sqlx::query_as::<_, InstalledPlugin>(
            "SELECT id, version, source_registry_id, runtime, manifest_json, \
                    package_blob_hash, package_sha256, enabled, status, last_error, \
                    installed_by, installed_at, updated_at \
             FROM plugins WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.db)
        .await?;
        Ok(row)
    }

    pub async fn install_plugin(
        &self,
        plugin: &NewInstalledPlugin,
        declared_scopes: &[String],
        confirmed_scopes: Option<&[String]>,
        policy: &crate::access::ExposurePolicy,
        override_zone: bool,
    ) -> Result<InstalledPlugin> {
        validate_grants(declared_scopes, confirmed_scopes)?;
        let mut tx = self.db.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1)::bigint)")
            .bind(&plugin.id)
            .execute(&mut *tx)
            .await?;
        let zone_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM network_zones WHERE id = $1)")
                .bind(&policy.min_zone_id)
                .fetch_one(&mut *tx)
                .await?;
        if !zone_exists {
            return Err(Error::invalid("min_zone_id", "unknown network zone"));
        }
        let now = unix_now();
        let row = save_package(&mut tx, plugin, now).await?;
        if let Some(scopes) = confirmed_scopes {
            sqlx::query("DELETE FROM plugin_grants WHERE plugin_id = $1")
                .bind(&plugin.id)
                .execute(&mut *tx)
                .await?;
            for scope in scopes {
                sqlx::query("INSERT INTO plugin_grants (plugin_id, scope, resource, granted_by, granted_at) VALUES ($1, $2, '*', $3, $4) ON CONFLICT DO NOTHING")
                    .bind(&plugin.id).bind(scope).bind(plugin.installed_by).bind(now)
                    .execute(&mut *tx).await?;
            }
        } else {
            sqlx::query("DELETE FROM plugin_grants WHERE plugin_id = $1 AND NOT (scope = ANY($2))")
                .bind(&plugin.id)
                .bind(declared_scopes)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("INSERT INTO exposure_policies (target_kind, target_id, min_zone_id, outside_ui, mask_metadata, allow_cross_zone_write_only) VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (target_kind, target_id) DO UPDATE SET min_zone_id = excluded.min_zone_id WHERE $7")
            .bind(policy.target_kind.as_str()).bind(&policy.target_id).bind(&policy.min_zone_id)
            .bind(policy.outside_ui.as_str()).bind(policy.mask_metadata)
            .bind(policy.allow_cross_zone_write_only).bind(override_zone).execute(&mut *tx).await?;
        tx.commit().await?;
        let _ = self
            .events
            .publish(CHANNEL_ACCESS_CHANGED, "policies")
            .await;
        let _ = self
            .events
            .publish(CHANNEL_PLUGINS_CHANGED, &format!("install:{}", row.id))
            .await;
        Ok(row)
    }

    pub async fn set_enabled(&self, id: &str, enabled: bool) -> Result<InstalledPlugin> {
        let status = if enabled { "active" } else { "disabled" };
        let row = sqlx::query_as::<_, InstalledPlugin>(
            "UPDATE plugins SET enabled = $2, status = $3, updated_at = $4 \
             WHERE id = $1 \
             RETURNING id, version, source_registry_id, runtime, manifest_json, \
                       package_blob_hash, package_sha256, enabled, status, last_error, \
                       installed_by, installed_at, updated_at",
        )
        .bind(id)
        .bind(enabled)
        .bind(status)
        .bind(unix_now())
        .fetch_optional(&self.db)
        .await?
        .ok_or(Error::NotFound)?;
        let _ = self
            .events
            .publish(CHANNEL_PLUGINS_CHANGED, &format!("toggle:{id}"))
            .await;
        Ok(row)
    }

    pub async fn set_status(&self, id: &str, status: &str, error: Option<&str>) -> Result<()> {
        sqlx::query(
            "UPDATE plugins SET status = $2, last_error = $3, updated_at = $4 WHERE id = $1",
        )
        .bind(id)
        .bind(status)
        .bind(error)
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn delete_plugin(&self, id: &str) -> Result<bool> {
        let result = sqlx::query("DELETE FROM plugins WHERE id = $1")
            .bind(id)
            .execute(&self.db)
            .await?;
        if result.rows_affected() > 0 {
            let _ = self
                .events
                .publish(CHANNEL_PLUGINS_CHANGED, &format!("delete:{id}"))
                .await;
            return Ok(true);
        }
        Ok(false)
    }

    pub async fn replace_grants(
        &self,
        plugin_id: &str,
        scopes: &[String],
        granted_by: Option<i64>,
    ) -> Result<Vec<PluginGrant>> {
        let now = unix_now();
        let mut tx = self.db.begin().await?;
        sqlx::query("DELETE FROM plugin_grants WHERE plugin_id = $1")
            .bind(plugin_id)
            .execute(&mut *tx)
            .await?;
        for scope in scopes {
            sqlx::query(
                "INSERT INTO plugin_grants (plugin_id, scope, resource, granted_by, granted_at) \
                 VALUES ($1, $2, '*', $3, $4) ON CONFLICT DO NOTHING",
            )
            .bind(plugin_id)
            .bind(scope)
            .bind(granted_by)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        self.list_grants(plugin_id).await
    }

    pub async fn list_grants(&self, plugin_id: &str) -> Result<Vec<PluginGrant>> {
        let rows = sqlx::query_as::<_, PluginGrant>(
            "SELECT plugin_id, scope, resource, granted_by, granted_at \
             FROM plugin_grants WHERE plugin_id = $1 ORDER BY scope ASC",
        )
        .bind(plugin_id)
        .fetch_all(&self.db)
        .await?;
        Ok(rows)
    }

    pub async fn list_configs(
        &self,
        plugin_id: &str,
        scope_kind: &str,
        scope_id: &str,
    ) -> Result<Vec<PluginConfigEntry>> {
        let rows = sqlx::query_as::<_, PluginConfigEntry>(
            "SELECT plugin_id, scope_kind, scope_id, key, value_ciphertext, is_secret, updated_at \
             FROM plugin_configs \
             WHERE plugin_id = $1 AND scope_kind = $2 AND scope_id = $3 \
             ORDER BY key ASC",
        )
        .bind(plugin_id)
        .bind(scope_kind)
        .bind(scope_id)
        .fetch_all(&self.db)
        .await?;
        Ok(rows)
    }

    pub async fn save_configs(
        &self,
        plugin_id: &str,
        scope_kind: &str,
        scope_id: &str,
        entries: &[(String, String, bool)],
        clear_keys: &[String],
    ) -> Result<()> {
        let now = unix_now();
        let mut tx = self.db.begin().await?;
        for key in clear_keys {
            sqlx::query(
                "DELETE FROM plugin_configs \
                 WHERE plugin_id = $1 AND scope_kind = $2 AND scope_id = $3 AND key = $4",
            )
            .bind(plugin_id)
            .bind(scope_kind)
            .bind(scope_id)
            .bind(key)
            .execute(&mut *tx)
            .await?;
        }
        for (key, value, is_secret) in entries {
            sqlx::query(
                "INSERT INTO plugin_configs \
                 (plugin_id, scope_kind, scope_id, key, value_ciphertext, is_secret, updated_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7) \
                 ON CONFLICT (plugin_id, scope_kind, scope_id, key) DO UPDATE SET \
                     value_ciphertext = excluded.value_ciphertext, \
                     is_secret = excluded.is_secret, \
                     updated_at = excluded.updated_at",
            )
            .bind(plugin_id)
            .bind(scope_kind)
            .bind(scope_id)
            .bind(key)
            .bind(value)
            .bind(*is_secret)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        let _ = self
            .events
            .publish(CHANNEL_PLUGINS_CHANGED, &format!("config:{plugin_id}"))
            .await;
        Ok(())
    }
}
