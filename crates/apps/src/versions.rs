use serde_json::json;
use sqlx::PgConnection;

use acloud_base::secret::unix_now;
use acloud_base::{Db, Result, Tx};
use acloud_people::By;
use acloud_rights::audit::record_by;

use super::artifacts::ComponentArtifact;
use super::door::enter;
use super::earlier::{EARLIER_EDITIONS, oldest};
use super::error::ComponentError;
use super::generations::{Generation, lock_scope};
use super::resolve::ArtifactRef;

const REMEMBER: &str = "INSERT INTO plugin_component_versions (plugin_id, digest, version, used_at)
    VALUES ($1, $2, $3, $4)
    ON CONFLICT (plugin_id, digest) DO UPDATE SET used_at = excluded.used_at";
const WENT_LIVE: &str = include_str!("../sql/went_live.sql");
const OUTDATED: &str = include_str!("../sql/outdated_versions.sql");
const LOCK_SCOPES: &str = "SELECT scope FROM plugin_component_scopes ORDER BY scope FOR UPDATE";
const FORGET_GENERATIONS: &str = "DELETE FROM plugin_component_generations g
    USING plugin_component_members m
    WHERE (m.scope, m.generation) = (g.scope, g.generation)
      AND (m.plugin_id, m.digest) IN (SELECT * FROM unnest($1::text[], $2::text[]))";
const REMOVE: &str = "DELETE FROM plugin_component_artifacts
    WHERE (plugin_id, digest) IN (SELECT * FROM unnest($1::text[], $2::text[]))";
const IS_STORED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_artifacts
    WHERE plugin_id = $1 AND digest = $2)";

pub(super) async fn remember(tx: &mut PgConnection, artifact: ComponentArtifact<'_>) -> Result<()> {
    sqlx::query(REMEMBER)
        .bind(artifact.plugin_id)
        .bind(artifact.digest)
        .bind(artifact.version)
        .bind(unix_now())
        .execute(tx)
        .await?;
    Ok(())
}

pub(super) async fn went_live(tx: &mut PgConnection, now: &Generation) -> Result<()> {
    sqlx::query(WENT_LIVE)
        .bind(&now.scope)
        .bind(now.generation - 1)
        .bind(now.generation)
        .bind(unix_now())
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn require_stored(
    tx: &mut Tx,
    scope: &str,
    wanted: &ArtifactRef,
    by: &By<'_>,
) -> std::result::Result<(), ComponentError> {
    let c = tx.conn().await?;
    enter(c, &wanted.plugin, by).await?;
    lock_scope(c, scope).await?;
    let is_stored: bool = sqlx::query_scalar(IS_STORED)
        .bind(&wanted.plugin)
        .bind(&wanted.digest)
        .fetch_one(c)
        .await
        .map_err(acloud_base::Error::from)?;
    if is_stored {
        return Ok(());
    }
    Err(ComponentError::UnknownArtifact {
        plugin: wanted.plugin.clone(),
        digest: wanted.digest.clone(),
    })
}

pub async fn remove_outdated(db: &Db, by: &By<'_>) -> Result<usize> {
    let mut tx = db.begin();
    let c = tx.conn().await?;
    let by = by.administering(c).await?;
    sqlx::query(LOCK_SCOPES).execute(&mut *c).await?;
    let found: Vec<(String, String, String)> = sqlx::query_as(OUTDATED)
        .bind(oldest())
        .bind(EARLIER_EDITIONS)
        .fetch_all(&mut *c)
        .await?;
    if found.is_empty() {
        return Ok(0);
    }
    let (plugins, digests): (Vec<&str>, Vec<&str>) = found
        .iter()
        .map(|(plugin, digest, _)| (plugin.as_str(), digest.as_str()))
        .unzip();
    for removal in [FORGET_GENERATIONS, REMOVE] {
        sqlx::query(removal)
            .bind(&plugins)
            .bind(&digests)
            .execute(&mut *c)
            .await?;
    }
    for (plugin, digest, version) in &found {
        let details = json!({"version": version, "digest": digest});
        record_by(c, by, "component.remove_version", plugin, details).await?;
    }
    tx.commit().await?;
    Ok(found.len())
}
