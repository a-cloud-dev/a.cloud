use serde_json::Value;

use crate::error::{Error, Result};
use crate::secret::unix_now;

use super::Plugins;
use super::model::{InstalledPlugin, PluginRegistry, is_registry_key};

impl Plugins {
    pub async fn list_registries(&self) -> Result<Vec<PluginRegistry>> {
        let rows = sqlx::query_as::<_, PluginRegistry>(
            "SELECT id, name, url, public_key_ed25519, enabled, etag, cached_index_json, synced_at, \
             sync_error FROM plugin_registries ORDER BY name ASC",
        )
        .fetch_all(&self.db)
        .await?;
        Ok(rows)
    }

    pub async fn upsert_registry(&self, registry: &PluginRegistry) -> Result<PluginRegistry> {
        require_key(&registry.public_key_ed25519)?;
        let row = sqlx::query_as::<_, PluginRegistry>(
            "INSERT INTO plugin_registries \
             (id, name, url, public_key_ed25519, enabled, etag, cached_index_json, synced_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
             ON CONFLICT (id) DO UPDATE SET \
                 name = excluded.name, \
                 url = excluded.url, \
                 public_key_ed25519 = excluded.public_key_ed25519, \
                 enabled = excluded.enabled, \
                 etag = CASE WHEN (plugin_registries.url, plugin_registries.public_key_ed25519) \
                     = (excluded.url, excluded.public_key_ed25519) \
                     THEN plugin_registries.etag ELSE '' END, \
                 cached_index_json = CASE \
                     WHEN (plugin_registries.url, plugin_registries.public_key_ed25519) \
                     = (excluded.url, excluded.public_key_ed25519) \
                     THEN plugin_registries.cached_index_json ELSE '{}' END, \
                 synced_at = CASE \
                     WHEN (plugin_registries.url, plugin_registries.public_key_ed25519) \
                     = (excluded.url, excluded.public_key_ed25519) \
                     THEN plugin_registries.synced_at END \
             RETURNING id, name, url, public_key_ed25519, enabled, etag, cached_index_json, \
                       synced_at, sync_error",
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

    pub async fn record_registry_sync(&self, id: &str, error: &str) -> Result<()> {
        sqlx::query("UPDATE plugin_registries SET sync_error = $2 WHERE id = $1")
            .bind(id)
            .bind(error)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn update_registry_cache(
        &self,
        id: &str,
        etag: &str,
        index_json: &Value,
    ) -> Result<()> {
        let key: Option<String> =
            sqlx::query_scalar("SELECT public_key_ed25519 FROM plugin_registries WHERE id = $1")
                .bind(id)
                .fetch_optional(&self.db)
                .await?;
        require_key(&key.ok_or(Error::NotFound)?)?;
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
}

fn require_key(candidate: &str) -> Result<()> {
    if is_registry_key(candidate) {
        Ok(())
    } else {
        Err(Error::invalid(
            "publicKey",
            "a registry needs its Ed25519 public key (64 hex characters)",
        ))
    }
}
