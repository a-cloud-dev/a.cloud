use crate::capabilities::sql::Migration;
use std::collections::BTreeSet;

use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::blobs::LOCK_BLOB;
use crate::error::Result;
use crate::secret::unix_now;

use super::super::Plugins;
use super::audit::record;
use super::error::ComponentError;
use super::interface::Interface;
use super::resolve::{ComponentImport, MAX_COMPONENT_INTERFACES};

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
        tx.commit().await?;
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
        tx.commit().await?;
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
        tx.commit().await?;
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
        tx.commit().await?;
        Ok(true)
    }
}

pub(super) async fn stage_on(
    tx: &mut PgConnection,
    staging: &ComponentStaging<'_>,
) -> std::result::Result<bool, ComponentError> {
    check_interfaces(staging)?;
    check_alarms(staging)?;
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
        "SELECT enabled FROM plugins WHERE id = $1 AND runtime = 'component' FOR UPDATE",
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

const ALARM_HANDLER: &str = "acloud:platform/alarm-handler@1.0.0";

fn check_alarms(staging: &ComponentStaging<'_>) -> Result<()> {
    let is_subscribed = staging.manifest["subscriptions"]
        .as_array()
        .is_some_and(|all| {
            all.iter()
                .any(|one| one["source"] == "platform" && one["name"] == "collection.alarm")
        });
    let is_exported = staging.exports.iter().any(|one| one == ALARM_HANDLER);
    if is_subscribed == is_exported {
        return Ok(());
    }
    Err(crate::Error::invalid(
        "subscriptions",
        if is_subscribed {
            "a subscription to platform/collection.alarm needs the export acloud:platform/alarm-handler@1.0.0"
        } else {
            "the export acloud:platform/alarm-handler@1.0.0 needs a subscription to platform/collection.alarm"
        },
    ))
}

const WEBHOOK_HANDLER: &str = "acloud:platform/webhook-handler@1.0.0";

fn check_webhooks(staging: &ComponentStaging<'_>) -> Result<()> {
    let is_named = staging.manifest["webhooks"]
        .as_object()
        .is_some_and(|all| !all.is_empty());
    let is_exported = staging.exports.iter().any(|one| one == WEBHOOK_HANDLER);
    if is_named == is_exported {
        return Ok(());
    }
    Err(crate::Error::invalid(
        "webhooks",
        "[webhooks] and the export acloud:platform/webhook-handler@1.0.0 need each other",
    ))
}

const SERVERS_SCOPE: &str = "acloud:platform/servers";

fn check_servers(staging: &ComponentStaging<'_>) -> Result<()> {
    let is_named = staging.manifest["servers"]
        .as_object()
        .is_some_and(|all| !all.is_empty());
    let is_asked = staging.manifest["capabilities"]["scopes"]
        .as_array()
        .is_some_and(|all| all.iter().any(|one| one == SERVERS_SCOPE));
    if !is_named || is_asked {
        return Ok(());
    }
    Err(crate::Error::invalid(
        "servers",
        "[servers] needs the right: add acloud:platform/servers to capabilities.scopes",
    ))
}

fn check_interfaces(staging: &ComponentStaging<'_>) -> Result<()> {
    let imports: Vec<&str> = staging
        .imports
        .iter()
        .map(|i| i.interface.as_str())
        .collect();
    let exports: Vec<&str> = staging.exports.iter().map(String::as_str).collect();
    for list in [imports, exports] {
        let unique: BTreeSet<&str> = list.iter().copied().collect();
        if list.len() > MAX_COMPONENT_INTERFACES
            || unique.len() != list.len()
            || list.iter().any(|id| Interface::parse(id).is_none())
        {
            return Err(crate::Error::invalid(
                "interfaces",
                "expected at most 64 distinct versioned WIT interfaces",
            ));
        }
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
