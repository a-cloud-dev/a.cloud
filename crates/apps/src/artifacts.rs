use acloud_base::Tx;
use acloud_people::{Administrator, By};
use acloud_store::Migration;

use serde_json::{Value, json};
use sqlx::PgConnection;

use acloud_base::Result;
use acloud_base::secret::unix_now;
use acloud_files::blobs::hold;

use super::DEFAULT_COMPONENT_SCOPE;
use super::claims::add_claims;
use super::error::ComponentError;
use super::files::{PackageFile, store_files};
use super::generations::lock_scope;
use super::model::is_registry_key;
use super::resolve::ComponentImport;
use super::staging_checks::{check_interfaces, check_servers, check_webhooks};
use super::versions::remember;
use super::withdrawals::refuse_offered;
use acloud_rights::audit::record_by;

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
    pub files: &'a [PackageFile],
    pub registry_id: Option<&'a str>,
}

#[derive(Clone, Copy)]
pub enum Trust<'a> {
    Authority(&'a str),
    Registry(&'a str),
}

pub async fn trust(
    tx: &mut Tx,
    whom: Trust<'_>,
    trusted: bool,
    by: &By<'_>,
) -> std::result::Result<(), ComponentError> {
    let c = tx.conn().await?;
    let by = by.administering(c).await?;
    let key;
    let authority = match whom {
        Trust::Authority(authority) => authority,
        Trust::Registry(registry) => {
            key = key_of(c, registry, trusted).await?;
            &key
        }
    };
    Ok(change_trust(c, authority, trusted, by).await?)
}

async fn key_of(c: &mut PgConnection, registry: &str, trusted: bool) -> Result<String> {
    let source: Option<(String, bool)> = sqlx::query_as(
        "SELECT public_key_ed25519, enabled FROM plugin_registries WHERE id = $1 FOR SHARE",
    )
    .bind(registry)
    .fetch_optional(c)
    .await?;
    let (key, enabled) = source.ok_or(acloud_base::Error::NotFound)?;
    let key = key.trim().to_ascii_lowercase();
    if (trusted && !enabled) || !is_registry_key(&key) {
        return Err(acloud_base::Error::invalid(
            "registry",
            "an enabled source with an Ed25519 key is required",
        ));
    }
    Ok(key)
}

#[derive(Debug, Default, PartialEq, Eq)]
#[must_use = "what came due for the app while it was removed is not settled yet"]
pub struct Returned(Option<String>);

impl Returned {
    pub fn app(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

pub async fn stage(
    tx: &mut Tx,
    staging: &ComponentStaging<'_>,
    by: &By<'_>,
) -> std::result::Result<Returned, ComponentError> {
    let c = tx.conn().await?;
    let by = by.administering(c).await?;
    lock_scope(c, DEFAULT_COMPONENT_SCOPE).await?;
    require_same_source(c, staging).await?;
    refuse_offered(c, staging).await?;
    stage_on(c, staging, by)
        .await?
        .ok_or(ComponentError::AdmissionRefused)
}

pub(super) async fn require_same_source(
    tx: &mut PgConnection,
    staging: &ComponentStaging<'_>,
) -> std::result::Result<(), ComponentError> {
    let plugin = staging.artifact.plugin_id;
    let source: Option<Option<String>> =
        sqlx::query_scalar("SELECT source_registry_id FROM plugins WHERE id = $1")
            .bind(plugin)
            .fetch_optional(tx)
            .await?;
    match source.flatten() {
        Some(source) if staging.registry_id != Some(source.as_str()) => {
            Err(ComponentError::OtherSource {
                plugin: plugin.to_owned(),
            })
        }
        _ => Ok(()),
    }
}

pub(super) async fn stage_on(
    tx: &mut PgConnection,
    staging: &ComponentStaging<'_>,
    by: Administrator<'_>,
) -> std::result::Result<Option<Returned>, ComponentError> {
    check_interfaces(staging)?;
    check_webhooks(staging)?;
    check_servers(staging)?;
    let artifact = staging.artifact;
    hold(&mut *tx, &[artifact.blob_hash]).await?;
    if !insert_identity(tx, staging, by).await? {
        return Ok(None);
    }
    let Some(returned) = claim_publisher(tx, artifact).await? else {
        return Ok(None);
    };
    if !insert_artifact(tx, staging).await? {
        return Ok(None);
    }
    remember(tx, artifact).await?;
    insert_interfaces(tx, staging).await?;
    insert_migrations(tx, staging).await?;
    store_files(tx, artifact, staging.files).await?;
    add_claims(tx, artifact.plugin_id, staging.manifest).await?;
    let details = json!({
        "version": artifact.version,
        "digest": artifact.digest,
        "authority": artifact.authority,
    });
    record_by(tx, by, "component.stage", artifact.plugin_id, details).await?;
    Ok(Some(returned))
}

pub(super) async fn set_desired_on(
    tx: &mut PgConnection,
    plugin: &str,
    desired: bool,
    by: Administrator<'_>,
) -> Result<bool> {
    let found: Option<bool> = sqlx::query_scalar(
        "SELECT enabled FROM plugins WHERE id = $1 AND runtime = 'component' FOR NO KEY UPDATE",
    )
    .bind(plugin)
    .fetch_optional(&mut *tx)
    .await?;
    let was_enabled = found.ok_or(acloud_base::Error::NotFound)?;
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
        record_by(tx, by, action, plugin, json!({})).await?;
    }
    Ok(was_enabled != desired)
}

async fn change_trust(
    tx: &mut PgConnection,
    authority: &str,
    trusted: bool,
    by: Administrator<'_>,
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
        record_by(tx, by, action, authority, json!({})).await?;
    }
    Ok(())
}

async fn insert_identity(
    tx: &mut PgConnection,
    staging: &ComponentStaging<'_>,
    by: Administrator<'_>,
) -> Result<bool> {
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
    .bind(by.id())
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
) -> std::result::Result<Option<Returned>, ComponentError> {
    let returned = claim_data(tx, artifact).await?;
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
        owner => Ok(owner.map(|_| returned)),
    }
}

const REMOVED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_data_owners
    WHERE plugin_id = $1 AND removed_at IS NOT NULL)";

async fn claim_data(
    tx: &mut PgConnection,
    artifact: ComponentArtifact<'_>,
) -> std::result::Result<Returned, ComponentError> {
    acloud_store::lock_app(tx, artifact.plugin_id)
        .await
        .map_err(acloud_base::Error::from)?;
    let was_removed: bool = sqlx::query_scalar(REMOVED)
        .bind(artifact.plugin_id)
        .fetch_one(&mut *tx)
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
    Ok(Returned(was_removed.then(|| artifact.plugin_id.to_owned())))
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

pub async fn trusts(c: &mut PgConnection, authority: &str) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM plugin_component_authorities WHERE id = $1 AND trusted)",
    )
    .bind(authority)
    .fetch_one(c)
    .await?)
}
