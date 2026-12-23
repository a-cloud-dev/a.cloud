use serde_json::Value;

use super::SqlHost;
use super::migrate::{Migration, check_migrations, pending};
use super::previous::leave_running_version_working;
use crate::capabilities::CapabilityResult;

const INTERFACE: &str = "acloud:platform/sql";

struct Release {
    migrations: Vec<Migration>,
    compatible_from: Option<i64>,
    has_store: bool,
    needs_store: bool,
}

fn declares_sql(manifest: &Value) -> bool {
    manifest["capabilities"]["scopes"]
        .as_array()
        .is_some_and(|scopes| scopes.iter().any(|scope| scope == INTERFACE))
}

impl SqlHost {
    async fn release(&self, plugin: &str, digest: &str) -> CapabilityResult<Release> {
        let rows: Vec<(i64, String, String)> = sqlx::query_as(
            "SELECT number, name, statements FROM plugin_component_migrations
             WHERE plugin_id = $1 AND digest = $2 ORDER BY number",
        )
        .bind(plugin)
        .bind(digest)
        .fetch_all(&self.inner.db)
        .await?;
        let (manifest, has_store): (Value, bool) = sqlx::query_as(
            "SELECT a.manifest_json,
                    EXISTS (SELECT 1 FROM plugin_sql_schemas s WHERE s.plugin_id = a.plugin_id)
             FROM plugin_component_artifacts a WHERE a.plugin_id = $1 AND a.digest = $2",
        )
        .bind(plugin)
        .bind(digest)
        .fetch_one(&self.inner.db)
        .await?;
        let needs_store = declares_sql(&manifest) || !rows.is_empty();
        let migrations = rows
            .into_iter()
            .map(|(number, name, statements)| Migration {
                number,
                name,
                statements,
            })
            .collect();
        Ok(Release {
            migrations,
            compatible_from: manifest["database"]["compatible_from"].as_i64(),
            has_store,
            needs_store,
        })
    }

    pub async fn planned(&self, plugin: &str, digest: &str) -> CapabilityResult<Vec<Migration>> {
        let release = self.release(plugin, digest).await?;
        check_migrations(&release.migrations)?;
        if !release.has_store {
            return Ok(release.migrations);
        }
        let mut connection = self.inner.db.acquire().await?;
        let waiting = pending(&mut connection, plugin, &release.migrations).await?;
        leave_running_version_working(&mut connection, plugin, &waiting, release.compatible_from)
            .await?;
        Ok(waiting.into_iter().cloned().collect())
    }

    pub async fn prepare_package(
        &self,
        plugin: &str,
        manifest: &Value,
        migrations: &[Migration],
    ) -> CapabilityResult<()> {
        let has_store: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM plugin_sql_schemas WHERE plugin_id = $1)",
        )
        .bind(plugin)
        .fetch_one(&self.inner.db)
        .await?;
        if !has_store && !declares_sql(manifest) && migrations.is_empty() {
            return Ok(());
        }
        let compatible_from = manifest["database"]["compatible_from"].as_i64();
        self.upgrade(plugin, migrations, compatible_from).await
    }

    pub async fn prepare_release(&self, plugin: &str, digest: &str) -> CapabilityResult<()> {
        let release = self.release(plugin, digest).await?;
        if !release.needs_store && !release.has_store {
            return Ok(());
        }
        self.upgrade(plugin, &release.migrations, release.compatible_from)
            .await
    }
}
