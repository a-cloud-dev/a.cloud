use serde_json::json;

use crate::secret::unix_now;
use acloud_base::audit::Outcome;

use super::super::Plugins;
use super::generations::{Generation, load_graph};
use super::resolve::ArtifactRef;

const ACTIVE: &str = include_str!("../../../sql/plugins/active_component_number.sql");
const BLOBS: &str = include_str!("../../../sql/plugins/load_component_blobs.sql");
const NUMBERS: &str = include_str!("../../../sql/plugins/component_generation_numbers.sql");
const RECORD: &str = include_str!("../../../sql/plugins/record_component_audit.sql");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentBlob {
    pub artifact: ArtifactRef,
    pub blob_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentFailure {
    pub actor: Option<i64>,
    pub plugin: String,
    pub denied: bool,
    pub reason: String,
}

impl Plugins {
    pub async fn active_component_number(&self, scope: &str) -> crate::Result<Option<i64>> {
        Ok(sqlx::query_scalar(ACTIVE)
            .bind(scope)
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn component_generation(
        &self,
        scope: &str,
        generation: i64,
    ) -> crate::Result<Option<Generation>> {
        let mut tx = self
            .db
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await?;
        let revision: Option<i64> =
            sqlx::query_scalar("SELECT revision FROM plugin_component_scopes WHERE scope = $1")
                .bind(scope)
                .fetch_optional(&mut *tx)
                .await?;
        let loaded = load_graph(&mut tx, scope, generation).await?;
        tx.commit().await?;
        Ok(revision
            .zip(loaded)
            .map(|(revision, (rollback_of, graph))| Generation {
                scope: scope.to_owned(),
                generation,
                revision,
                rollback_of,
                graph,
            }))
    }

    pub async fn component_generation_numbers(&self, scope: &str) -> crate::Result<Vec<i64>> {
        Ok(sqlx::query_scalar(NUMBERS)
            .bind(scope)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn component_blobs(
        &self,
        artifacts: &[ArtifactRef],
    ) -> crate::Result<Vec<ComponentBlob>> {
        let (plugins, digests): (Vec<&str>, Vec<&str>) = artifacts
            .iter()
            .map(|a| (a.plugin.as_str(), a.digest.as_str()))
            .unzip();
        let rows: Vec<(String, String, String)> = sqlx::query_as(BLOBS)
            .bind(plugins)
            .bind(digests)
            .fetch_all(&self.db)
            .await?;
        Ok(rows
            .into_iter()
            .map(|(plugin, digest, blob_hash)| ComponentBlob {
                artifact: ArtifactRef::new(plugin, digest),
                blob_hash,
            })
            .collect())
    }

    pub async fn record_component_failure(
        &self,
        scope: &str,
        failure: &ComponentFailure,
    ) -> crate::Result<()> {
        sqlx::query(RECORD)
            .bind(unix_now())
            .bind(failure.actor)
            .bind(if failure.denied {
                "component.deny"
            } else {
                "component.fail"
            })
            .bind(Outcome::Fail.as_str())
            .bind(&failure.plugin)
            .bind(json!({"scope": scope, "reason": failure.reason}))
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
