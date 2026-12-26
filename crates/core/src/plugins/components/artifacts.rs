use crate::capabilities::lock_plugin;
use crate::capabilities::sql::Migration;
use crate::plugins::commit_rights;

use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::blobs::LOCK_BLOB;
use crate::error::Result;
use crate::secret::unix_now;

use super::super::Plugins;
use super::audit::record;
use super::claims::add_claims;
use super::error::ComponentError;
use super::resolve::ComponentImport;
use super::staging_checks::{check_interfaces, check_servers, check_webhooks};

#[derive(Clone, Copy)]
pub struct ComponentArtifact<'a> {
    pub plugin_id: &'a str,
    pub version: &'a str,
    pub digest: &'a str,
    pub blob_hash: &'a str,
    pub authority: &'a str,
}

#[derive(Clone, Copy)]
pub struct ComponentStaging<'a> {
    pub artifact: ComponentArtifact<'a>,
    pub manifest: &'a Value,
    pub imports: &'a [ComponentImport],
    pub exports: &'a [String],
    pub migrations: &'a [Migration],
    pub registry_id: Option<&'a str>,
    pub actor: Option<i64>,
}

impl Plugins {
    pub async fn set_component_authority(
        &self,
        authority: &str,
        trusted: bool,
        actor: Option<i64>,
    ) -> Result<()> {
        let mut tx = self.db.begin().await?;
        change_trust(&mut tx, authority, trusted, actor).await?;
        commit_rights(tx).await?;
        Ok(())
    }

    pub async fn set_component_registry_trust(
        &self,
        registry: &str,
        trusted: bool,
        actor: Option<i64>,
    ) -> Result<()> {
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
        change_trust(&mut tx, &key, trusted, actor).await?;
        commit_rights(tx).await?;
        Ok(())
    }

    pub async fn set_component_desired_enabled(
        &self,
        plugin: &str,
        desired: bool,
        actor: Option<i64>,
    ) -> Result<()> {
        let mut tx = self.db.begin().await?;
        set_desired_on(&mut tx, plugin, desired, actor).await?;
        commit_rights(tx).await?;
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

    pub async fn stage_component_artifact(
        &self,
        staging: &ComponentStaging<'_>,
    ) -> std::result::Result<bool, ComponentError> {
        let mut tx = self.db.begin().await?;
        if !stage_on(&mut tx, staging).await? {
            tx.rollback().await?;
            return Ok(false);
        }
        commit_rights(tx).await?;
        Ok(true)
    }
}

pub(super) async fn stage_on(
    tx: &mut PgConnection,
    staging: &ComponentStaging<'_>,
) -> std::result::Result<bool, ComponentError> {
    check_interfaces(staging)?;
    check_webhooks(staging)?;
    check_servers(staging)?;
    let artifact = staging.artifact;
    sqlx::query(LOCK_BLOB)
        .bind(artifact.blob_hash)
        .fetch_one(&mut *tx)
        .await?;
    if !insert_identity(tx, staging).await?
        || !claim_publisher(tx, artifact).await?
        || !insert_artifact(tx, staging).await?
    {
        return Ok(false);
    }
    insert_interfaces(tx, staging).await?;
    insert_migrations(tx, staging).await?;
    add_claims(tx, artifact.plugin_id, staging.manifest).await?;
    let details = json!({
        "version": artifact.version,
        "digest": artifact.digest,
        "authority": artifact.authority,
    });
    record(
        tx,
        staging.actor,
        "component.stage",
        artifact.plugin_id,
        details,
    )
    .await?;
    Ok(true)
}

pub(super) async fn set_desired_on(
    tx: &mut PgConnection,
    plugin: &str,
    desired: bool,
    actor: Option<i64>,
) -> Result<()> {
    let found: Option<bool> = sqlx::query_scalar(
        "SELECT enabled FROM plugins WHERE id = $1 AND runtime = 'component' FOR NO KEY UPDATE",
    )
    .bind(plugin)
    .fetch_optional(&mut *tx)
    .await?;
    let was_enabled = found.ok_or(crate::Error::NotFound)?;
    sqlx::query("UPDATE plugins SET enabled = $2, status = $3, updated_at = $4 WHERE id = $1")
        .bind(plugin)
        .bind(desired)
        .bind(if desired { "active" } else { "disabled" })
        .bind(unix_now())
        .execute(&mut *tx)
        .await?;
    if was_enabled != desired {
        let action = if desired {
            "component.enable"
        } else {
            "component.disable"
        };
        record(tx, actor, action, plugin, json!({})).await?;
    }
    Ok(())
}

async fn change_trust(
    tx: &mut PgConnection,
    authority: &str,
    trusted: bool,
    actor: Option<i64>,
) -> Result<()> {
    let changed = sqlx::query(
        "INSERT INTO plugin_component_authorities (id, trusted) VALUES ($1, $2)
         ON CONFLICT (id) DO UPDATE SET trusted = excluded.trusted,
             generation = plugin_component_authorities.generation + 1
         WHERE plugin_component_authorities.trusted <> excluded.trusted",
    )
    .bind(authority)
    .bind(trusted)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        != 0;
    if changed {
        let action = if trusted {
            "component.trust"
        } else {
            "component.distrust"
        };
        record(tx, actor, action, authority, json!({})).await?;
    }
    Ok(())
}

async fn insert_identity(tx: &mut PgConnection, staging: &ComponentStaging<'_>) -> Result<bool> {
    let artifact = staging.artifact;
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
    .bind(staging.manifest)
    .bind(staging.registry_id)
    .bind(staging.actor)
    .execute(&mut *tx)
    .await?;
    let trusted: Option<bool> = sqlx::query_scalar(
        "SELECT trusted FROM plugin_component_authorities WHERE id = $1 FOR SHARE",
    )
    .bind(artifact.authority)
    .fetch_optional(&mut *tx)
    .await?;
    Ok(trusted == Some(true))
}

async fn claim_publisher(
    tx: &mut PgConnection,
    artifact: ComponentArtifact<'_>,
) -> std::result::Result<bool, ComponentError> {
    claim_data(tx, artifact).await?;
    sqlx::query(
        "INSERT INTO plugin_component_publishers (plugin_id, authority)
         SELECT id, $2 FROM plugins WHERE id = $1 AND runtime = 'component'
         ON CONFLICT (plugin_id) DO NOTHING",
    )
    .bind(artifact.plugin_id)
    .bind(artifact.authority)
    .execute(&mut *tx)
    .await?;
    let owner: Option<String> = sqlx::query_scalar(
        "SELECT authority FROM plugin_component_publishers WHERE plugin_id = $1",
    )
    .bind(artifact.plugin_id)
    .fetch_optional(&mut *tx)
    .await?;
    match owner {
        Some(owner) if owner != artifact.authority => Err(ComponentError::ForeignPublisher {
            plugin: artifact.plugin_id.to_owned(),
        }),
        owner => Ok(owner.is_some()),
    }
}

const DROP_OVERDUE_MAIL: &str = "UPDATE outgoing_messages
    SET state = 'failed', statuses = array_replace(statuses, 'pending', 'failed'),
        error = 'the app was removed when this was due', content = NULL
    WHERE plugin_id = $1 AND state IN ('waiting', 'sending') AND send_at <= $2
      AND EXISTS (SELECT 1 FROM plugin_data_owners d
          WHERE d.plugin_id = $1 AND d.removed_at IS NOT NULL)";

async fn claim_data(
    tx: &mut PgConnection,
    artifact: ComponentArtifact<'_>,
) -> std::result::Result<(), ComponentError> {
    lock_plugin(tx, artifact.plugin_id).await?;
    sqlx::query(DROP_OVERDUE_MAIL)
        .bind(artifact.plugin_id)
        .bind(crate::secret::unix_now())
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO plugin_data_owners AS kept (plugin_id, authority, name)
         SELECT id, $2, coalesce(manifest_json ->> 'name', id)
         FROM plugins WHERE id = $1 AND runtime = 'component'
         ON CONFLICT (plugin_id) DO UPDATE SET name = excluded.name, removed_at = NULL
         WHERE kept.authority = excluded.authority",
    )
    .bind(artifact.plugin_id)
    .bind(artifact.authority)
    .execute(&mut *tx)
    .await?;
    let is_left_by_another: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM plugin_data_owners d
             WHERE d.plugin_id = $1 AND d.authority <> $2
               AND NOT EXISTS (SELECT 1 FROM plugin_component_publishers p
                   WHERE p.plugin_id = d.plugin_id))",
    )
    .bind(artifact.plugin_id)
    .bind(artifact.authority)
    .fetch_one(&mut *tx)
    .await?;
    if is_left_by_another {
        return Err(ComponentError::LeftData {
            plugin: artifact.plugin_id.to_owned(),
        });
    }
    Ok(())
}

async fn insert_artifact(tx: &mut PgConnection, staging: &ComponentStaging<'_>) -> Result<bool> {
    let artifact = staging.artifact;
    let inserted = sqlx::query(
        "INSERT INTO plugin_component_artifacts
         (plugin_id, digest, version, blob_hash, authority, manifest_json)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(artifact.plugin_id)
    .bind(artifact.digest)
    .bind(artifact.version)
    .bind(artifact.blob_hash)
    .bind(artifact.authority)
    .bind(staging.manifest)
    .execute(&mut *tx)
    .await?;
    Ok(inserted.rows_affected() == 1)
}

async fn insert_migrations(tx: &mut PgConnection, staging: &ComponentStaging<'_>) -> Result<()> {
    let artifact = staging.artifact;
    for migration in staging.migrations {
        sqlx::query(
            "INSERT INTO plugin_component_migrations
             (plugin_id, digest, number, name, statements) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(artifact.plugin_id)
        .bind(artifact.digest)
        .bind(migration.number)
        .bind(&migration.name)
        .bind(&migration.statements)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

async fn insert_interfaces(tx: &mut PgConnection, staging: &ComponentStaging<'_>) -> Result<()> {
    let artifact = staging.artifact;
    let imports: Vec<&str> = staging
        .imports
        .iter()
        .map(|i| i.interface.as_str())
        .collect();
    let required: Vec<bool> = staging.imports.iter().map(|i| i.required).collect();
    sqlx::query(
        "INSERT INTO plugin_component_imports (plugin_id, digest, interface_id, required)
         SELECT $1, $2, * FROM unnest($3::text[], $4::bool[])",
    )
    .bind(artifact.plugin_id)
    .bind(artifact.digest)
    .bind(imports)
    .bind(required)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO plugin_component_exports (plugin_id, digest, interface_id)
         SELECT $1, $2, * FROM unnest($3::text[])",
    )
    .bind(artifact.plugin_id)
    .bind(artifact.digest)
    .bind(staging.exports)
    .execute(&mut *tx)
    .await?;
    Ok(())
}
