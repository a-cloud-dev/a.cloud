use std::sync::Arc;

use acloud_apps::{ArtifactRef, Schema, planned, prepare};
use acloud_base::Db;
use acloud_core::Cloud;
use acloud_core::servers::Servers;
use acloud_people::By;
use acloud_platform::{Border, Host, Platform};
use acloud_store::{Limits, Stores};

use super::surroundings::{Surroundings, Vault};

pub(super) struct Services {
    pub(super) capabilities: Host,
    pub(super) sql: Stores,
    db: Db,
    pub(super) servers: Servers,
    pub(super) platform: Arc<Platform>,
}

pub struct PendingMigration {
    pub plugin: String,
    pub number: i64,
    pub name: String,
}

#[derive(Debug, thiserror::Error)]
#[error("{plugin}: {error}")]
pub struct SchemaFailure {
    pub plugin: String,
    pub error: acloud_store::Error,
}

impl Services {
    pub(super) async fn start(
        cloud: &Cloud,
        capabilities: Host,
        border: Border,
        around: Arc<dyn Surroundings>,
    ) -> Result<Self, String> {
        let sql = Stores::new(
            cloud.db.clone(),
            cloud.owner.clone(),
            Arc::new(Vault(around)),
            Limits::default(),
        );
        sql.recover().await.map_err(|error| error.to_string())?;
        let platform = Platform::new(capabilities.clone(), sql.clone(), border)
            .map_err(|error| error.to_string())?;
        Ok(Self {
            capabilities,
            sql,
            db: cloud.base.clone(),
            servers: cloud.servers.clone(),
            platform,
        })
    }

    pub(super) async fn pending(
        &self,
        order: &[ArtifactRef],
    ) -> Result<Vec<PendingMigration>, SchemaFailure> {
        let mut pending = Vec::new();
        for artifact in order {
            let digest = &artifact.digest;
            let waiting = planned(
                &self.sql,
                &self.db,
                &artifact.plugin,
                Schema::Staged { digest },
            )
            .await
            .map_err(failed(artifact))?;
            pending.extend(waiting.into_iter().map(|migration| PendingMigration {
                plugin: artifact.plugin.clone(),
                number: migration.number,
                name: migration.name,
            }));
        }
        Ok(pending)
    }

    pub(super) async fn upgrade(
        &self,
        order: &[ArtifactRef],
        by: &By<'_>,
    ) -> Result<(), SchemaFailure> {
        self.pending(order).await?;
        for artifact in order {
            let digest = &artifact.digest;
            let app = (artifact.plugin.as_str(), Schema::Staged { digest });
            prepare(&self.sql, &self.db, app, by)
                .await
                .map_err(failed(artifact))?;
        }
        Ok(())
    }
}

fn failed(artifact: &ArtifactRef) -> impl FnOnce(acloud_store::Error) -> SchemaFailure {
    let plugin = artifact.plugin.clone();
    |error| SchemaFailure { plugin, error }
}
