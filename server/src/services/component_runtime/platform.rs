use std::sync::Arc;

use acloud_apps::{ArtifactRef, Schema, planned, prepare};
use acloud_base::Db;
use acloud_core::Cloud;
use acloud_people::By;
use acloud_platform::{Border, Platform};
use acloud_platform::{Host, Outside};
use acloud_store::{Limits, SecretVault, Stores, VaultError};

use crate::identity::vault;
use crate::services::ChildPainter;

struct AppKeyVault;

impl SecretVault for AppKeyVault {
    fn seal(&self, plain: &str) -> Result<String, VaultError> {
        vault::seal(plain).map_err(|error| {
            tracing::error!(%error, "cannot seal a plugin secret");
            VaultError
        })
    }

    fn open(&self, sealed: &str) -> Result<String, VaultError> {
        vault::open(sealed).map_err(|error| {
            tracing::error!(%error, "cannot open a plugin secret");
            VaultError
        })
    }
}

pub(crate) fn host(cloud: &Cloud) -> Host {
    Host::new(
        cloud,
        Outside {
            vault: Arc::new(AppKeyVault),
            painter: Arc::new(ChildPainter::default()),
            public_url: laravel::config().app.url.clone(),
        },
    )
}

pub(super) struct Services {
    pub(super) capabilities: Host,
    pub(super) sql: Stores,
    db: Db,
    pub(super) platform: Arc<Platform>,
}

pub(crate) struct PendingMigration {
    pub(crate) plugin: String,
    pub(crate) number: i64,
    pub(crate) name: String,
}

#[derive(Debug, thiserror::Error)]
#[error("{plugin}: {error}")]
pub(crate) struct SchemaFailure {
    pub(crate) plugin: String,
    pub(crate) error: acloud_store::Error,
}

impl Services {
    pub(super) async fn start(
        cloud: &Cloud,
        capabilities: Host,
        border: Border,
    ) -> Result<Self, String> {
        let sql = Stores::new(
            cloud.db.clone(),
            cloud.owner.clone(),
            Arc::new(AppKeyVault),
            Limits::default(),
        );
        sql.recover().await.map_err(|error| error.to_string())?;
        let platform = Platform::new(capabilities.clone(), sql.clone(), border)
            .map_err(|error| error.to_string())?;
        Ok(Self {
            capabilities,
            sql,
            db: cloud.base.clone(),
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
