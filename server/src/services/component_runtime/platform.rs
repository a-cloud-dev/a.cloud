use std::sync::Arc;

use crate::config::CallsConfig;
use acloud_core::Cloud;
use acloud_core::capabilities::sql::{SecretVault, SqlHost, SqlLimits, VaultError};
use acloud_core::capabilities::{Capabilities, CapabilityError, ChatServer};
use acloud_core::plugins::ArtifactRef;
use acloud_platform::Platform;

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

pub(super) struct Services {
    pub(super) capabilities: Capabilities,
    pub(super) sql: SqlHost,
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
    pub(crate) error: CapabilityError,
}

impl Services {
    pub(super) async fn start(cloud: &Cloud, chat: Arc<dyn ChatServer>) -> Result<Self, String> {
        let capabilities = Capabilities::new(cloud.db.clone())
            .with_blobs(cloud.blobs.clone())
            .with_mail(cloud.mail.clone())
            .with_chat(cloud.chat.clone(), Some(chat))
            .with_calls(laravel::config().section::<CallsConfig>().enabled())
            .with_vault(Arc::new(AppKeyVault))
            .with_public_url(&laravel::config().app.url)
            .with_files(cloud.files.clone())
            .with_preview_painter(Arc::new(ChildPainter::default()));
        let sql = SqlHost::new(
            cloud.db.clone(),
            Arc::new(AppKeyVault),
            SqlLimits::default(),
        );
        sql.recover().await.map_err(|error| error.to_string())?;
        let platform =
            Platform::new(capabilities.clone(), sql.clone()).map_err(|error| error.to_string())?;
        Ok(Self {
            capabilities,
            sql,
            platform,
        })
    }

    pub(super) async fn pending(
        &self,
        order: &[ArtifactRef],
    ) -> Result<Vec<PendingMigration>, SchemaFailure> {
        let mut pending = Vec::new();
        for artifact in order {
            let waiting = self
                .sql
                .planned(&artifact.plugin, &artifact.digest)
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

    pub(super) async fn upgrade(&self, order: &[ArtifactRef]) -> Result<(), SchemaFailure> {
        self.pending(order).await?;
        for artifact in order {
            self.sql
                .prepare_release(&artifact.plugin, &artifact.digest)
                .await
                .map_err(failed(artifact))?;
        }
        Ok(())
    }
}

fn failed(artifact: &ArtifactRef) -> impl FnOnce(CapabilityError) -> SchemaFailure {
    let plugin = artifact.plugin.clone();
    |error| SchemaFailure { plugin, error }
}
