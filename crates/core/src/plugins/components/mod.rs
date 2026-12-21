mod activation;

use crate::blobs::LOCK_BLOB;
use crate::error::Result;
use crate::secret::unix_now;

use super::Plugins;

#[derive(Clone, Copy)]
pub struct ComponentArtifact<'a> {
    pub plugin_id: &'a str,
    pub version: &'a str,
    pub digest: &'a str,
    pub blob_hash: &'a str,
    pub authority: &'a str,
}

#[derive(Clone, Copy)]
pub struct ComponentBinding<'a> {
    pub consumer: &'a str,
    pub consumer_digest: &'a str,
    pub provider: &'a str,
    pub provider_digest: &'a str,
    pub interface_id: &'a str,
}

#[derive(Debug, Eq, PartialEq, sqlx::FromRow)]
pub struct ActiveComponentBinding {
    pub consumer: String,
    pub consumer_digest: String,
    pub provider: String,
    pub provider_digest: String,
    pub interface_id: String,
    pub consumer_blob_hash: String,
    pub provider_blob_hash: String,
    pub activation_epoch: i64,
}

impl Plugins {
    pub async fn set_component_authority(&self, authority: &str, trusted: bool) -> Result<()> {
        sqlx::query(
            "INSERT INTO plugin_component_authorities (id, trusted) VALUES ($1, $2)
             ON CONFLICT (id) DO UPDATE SET trusted = excluded.trusted,
                 generation = plugin_component_authorities.generation + 1
             WHERE plugin_component_authorities.trusted <> excluded.trusted",
        )
        .bind(authority)
        .bind(trusted)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn set_component_registry_trust(&self, registry: &str, trusted: bool) -> Result<()> {
        let mut tx = self.db.begin().await?;
        let source: Option<(String, bool)> = sqlx::query_as(
            "SELECT public_key_ed25519, enabled FROM plugin_registries WHERE id = $1 FOR SHARE",
        )
        .bind(registry)
        .fetch_optional(&mut *tx)
        .await?;
        let (key, enabled) = source.ok_or(crate::Error::NotFound)?;
        let key = key.trim().to_ascii_lowercase();
        if (trusted && !enabled) || key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(crate::Error::invalid(
                "registry",
                "an enabled source with an Ed25519 key is required",
            ));
        }
        sqlx::query(
            "INSERT INTO plugin_component_authorities (id, trusted) VALUES ($1, $2)
             ON CONFLICT (id) DO UPDATE SET trusted = excluded.trusted,
                 generation = plugin_component_authorities.generation + 1
             WHERE plugin_component_authorities.trusted <> excluded.trusted",
        )
        .bind(key)
        .bind(trusted)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Desired operator enablement only. Actual readiness requires an active binding epoch.
    pub async fn set_component_desired_enabled(&self, plugin: &str, desired: bool) -> Result<()> {
        let done = sqlx::query(
            "UPDATE plugins SET enabled = $2, status = $3, updated_at = $4
             WHERE id = $1 AND runtime = 'component'",
        )
        .bind(plugin)
        .bind(desired)
        .bind(if desired { "active" } else { "disabled" })
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        if done.rows_affected() != 1 {
            return Err(crate::Error::NotFound);
        }
        Ok(())
    }

    pub async fn is_component_authority_trusted(&self, authority: &str) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM plugin_component_authorities WHERE id = $1 AND trusted)",
        )
        .bind(authority)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn stage_component_artifact(&self, artifact: ComponentArtifact<'_>) -> Result<bool> {
        self.stage_component_artifact_with_manifest(artifact, &serde_json::json!({}), None, None)
            .await
    }

    pub async fn stage_component_artifact_with_manifest(
        &self,
        artifact: ComponentArtifact<'_>,
        manifest: &serde_json::Value,
        registry_id: Option<&str>,
        actor: Option<i64>,
    ) -> Result<bool> {
        let mut tx = self.db.begin().await?;
        sqlx::query(LOCK_BLOB)
            .bind(artifact.blob_hash)
            .fetch_one(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO plugins
             (id, version, runtime, manifest_json, enabled, status, installed_at, updated_at,
              source_registry_id, installed_by)
             VALUES ($1, $2, 'component', $4, false, 'disabled', $3, $3, $5, $6)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(artifact.plugin_id)
        .bind(artifact.version)
        .bind(unix_now())
        .bind(manifest)
        .bind(registry_id)
        .bind(actor)
        .execute(&mut *tx)
        .await?;
        let staged = sqlx::query(
            "INSERT INTO plugin_component_artifacts (plugin_id, digest, version, blob_hash, authority)
             SELECT p.id, $2, $3, $4, a.id FROM plugins p
             JOIN plugin_component_authorities a ON a.id = $5 AND a.trusted
             WHERE p.id = $1 AND p.runtime = 'component'
             FOR SHARE OF p, a",
        )
        .bind(artifact.plugin_id)
        .bind(artifact.digest)
        .bind(artifact.version)
        .bind(artifact.blob_hash)
        .bind(artifact.authority)
        .execute(&mut *tx)
        .await?
        .rows_affected() == 1;
        if staged {
            tx.commit().await?;
        } else {
            tx.rollback().await?;
        }
        Ok(staged)
    }
}
