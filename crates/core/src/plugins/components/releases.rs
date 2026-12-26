use acloud_store::{Migration, Plan, Stores};
use serde_json::Value;
use sqlx::PgPool;

use crate::capabilities::CapabilityResult;
use crate::plugins::Installer;

const INTERFACE: &str = "acloud:platform/sql";

struct Release {
    migrations: Vec<Migration>,
    compatible_from: Option<i64>,
    needs_store: bool,
}

fn declares_sql(manifest: &Value) -> bool {
    manifest["capabilities"]["scopes"]
        .as_array()
        .is_some_and(|scopes| scopes.iter().any(|scope| scope == INTERFACE))
}

fn compatible_from(manifest: &Value) -> Option<i64> {
    manifest["database"]["compatible_from"].as_i64()
}

async fn release(db: &PgPool, app: &str, digest: &str) -> CapabilityResult<Release> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT number, name, statements FROM plugin_component_migrations
         WHERE plugin_id = $1 AND digest = $2 ORDER BY number",
    )
    .bind(app)
    .bind(digest)
    .fetch_all(db)
    .await?;
    let manifest: Value = sqlx::query_scalar(
        "SELECT manifest_json FROM plugin_component_artifacts
         WHERE plugin_id = $1 AND digest = $2",
    )
    .bind(app)
    .bind(digest)
    .fetch_one(db)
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
        compatible_from: compatible_from(&manifest),
        needs_store,
    })
}

impl Installer {
    pub async fn planned_migrations(
        &self,
        stores: &Stores,
        app: &str,
        digest: &str,
    ) -> CapabilityResult<Vec<Migration>> {
        let release = release(&self.db, app, digest).await?;
        let plan = Plan::new(&release.migrations, release.compatible_from)?;
        Ok(stores.check(app, &plan).await?)
    }

    pub async fn prepare_package_store(
        &self,
        stores: &Stores,
        app: &str,
        manifest: &Value,
        migrations: &[Migration],
    ) -> CapabilityResult<()> {
        if !declares_sql(manifest) && migrations.is_empty() && !stores.exists(app).await? {
            return Ok(());
        }
        let plan = Plan::new(migrations, compatible_from(manifest))?;
        Ok(stores.migrate(app, &plan).await?)
    }

    pub async fn prepare_release_store(
        &self,
        stores: &Stores,
        app: &str,
        digest: &str,
    ) -> CapabilityResult<()> {
        let release = release(&self.db, app, digest).await?;
        if !release.needs_store && !stores.exists(app).await? {
            return Ok(());
        }
        let plan = Plan::new(&release.migrations, release.compatible_from)?;
        Ok(stores.migrate(app, &plan).await?)
    }
}
