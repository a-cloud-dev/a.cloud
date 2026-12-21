mod activation;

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

    pub async fn stage_component_artifact(&self, artifact: ComponentArtifact<'_>) -> Result<bool> {
        let mut tx = self.db.begin().await?;
        sqlx::query(
            "INSERT INTO plugins
             (id, version, runtime, manifest_json, enabled, status, installed_at, updated_at)
             VALUES ($1, $2, 'component', '{}', false, 'disabled', $3, $3)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(artifact.plugin_id)
        .bind(artifact.version)
        .bind(unix_now())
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
