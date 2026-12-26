use std::path::PathBuf;

use acloud_core::Cloud;
use acloud_core::backup::AppKey;
use laravel::Application;
use laravel::console::{Console, clap, command};
use laravel::prelude::Inject;

use crate::config::CloudConfig;

const OLDER_DATABASE: &str = "The database belongs to an older version of a.cloud, and this version would change it. Make the backup with the version that is running.";

fn current_key() -> (String, bool) {
    let key = laravel::config().app.key.clone().unwrap_or_default();
    let is_environment = std::env::var("APP_KEY").is_ok_and(|value| !value.is_empty());
    (key, is_environment)
}

#[derive(clap::Parser)]
#[command(
    name = "backup:create",
    about = "Write a consistent backup of the database and all files into a new directory, while the server runs"
)]
pub(super) struct BackupCreate {
    #[arg(help = "A directory that does not hold a backup yet")]
    dir: PathBuf,
}

#[command]
impl BackupCreate {
    async fn handle(self, app: &Application, console: &mut Console) -> laravel::Result<u8> {
        let config = app.config().section::<CloudConfig>();
        if Cloud::has_outstanding_migrations(&config.database_url).await? {
            console.error(OLDER_DATABASE);
            return Ok(1);
        }
        let cloud = laravel::resolve::<Cloud>().await?;
        let (key, from_environment) = current_key();
        let key = AppKey {
            value: &key,
            from_environment,
        };
        match cloud.backups.create(&self.dir, key).await {
            Ok(manifest) => {
                let rows: i64 = manifest.tables.iter().map(|table| table.rows).sum();
                console.success(format!(
                    "Backup written to {}: {} tables, {rows} rows, {} files of content, {} bytes.",
                    self.dir.display(),
                    manifest.tables.len(),
                    manifest.blob_count,
                    manifest.blob_bytes
                ));
                console.warn("The backup holds password hashes, secrets and all files. Keep it private and store it encrypted.");
                if manifest.key_included {
                    console.info("The application key is in the backup as app.key. Without it two-factor secrets and single sign-on secrets cannot be read.");
                } else {
                    console.warn(format!(
                        "APP_KEY comes from the environment and is NOT in the backup (fingerprint {}). Keep it safe: without it two-factor secrets and single sign-on secrets cannot be read.",
                        manifest.key_fingerprint
                    ));
                }
                Ok(0)
            }
            Err(error) => {
                console.error(format!("The backup failed: {error}"));
                Ok(1)
            }
        }
    }
}

#[derive(clap::Parser)]
#[command(
    name = "backup:restore",
    about = "Restore a backup into an empty instance, whose database holds no data; the schema is migrated first"
)]
pub(super) struct BackupRestore {
    #[arg(help = "The directory written by backup:create")]
    dir: PathBuf,
}

#[command]
impl BackupRestore {
    async fn handle(
        self,
        app: &Application,
        cloud: Inject<Cloud>,
        console: &mut Console,
    ) -> laravel::Result<u8> {
        if super::serve::migrate(app, &cloud, console).await? != 0 {
            return Ok(1);
        }
        let (key, from_environment) = current_key();
        let key = AppKey {
            value: &key,
            from_environment,
        };
        match cloud.backups.restore(&self.dir, key).await {
            Ok(restored) => {
                console.success(format!(
                    "Restored {} tables, {} rows and {} files of content.",
                    restored.tables, restored.rows, restored.blobs
                ));
                Ok(0)
            }
            Err(error) => {
                console.error(format!("The restore failed: {error}"));
                Ok(1)
            }
        }
    }
}
