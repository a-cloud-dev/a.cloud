use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};

use acloud_core::capabilities::{CapabilityResult, audit};

const OPENERS: &str = include_str!("../../sql/file_openers.sql");
const DEFAULTS: &str = "SELECT extension, plugin_id, person_id IS NULL AS is_for_all
    FROM plugin_open_defaults WHERE tenant = $1 AND (person_id = $2 OR person_id IS NULL)";
const DEFAULTS_FOR_ALL: &str = "SELECT extension FROM plugin_open_defaults
    WHERE tenant = $1 AND person_id IS NULL AND plugin_id = $2";
const SET: &str = "INSERT INTO plugin_open_defaults (tenant, person_id, extension, plugin_id)
    VALUES ($1, $2, $3, $4)
    ON CONFLICT (tenant, person_id, extension) DO UPDATE SET plugin_id = excluded.plugin_id";
const UNSET: &str = "DELETE FROM plugin_open_defaults
    WHERE tenant = $1 AND person_id IS NOT DISTINCT FROM $2 AND extension = $3
        AND ($4::text IS NULL OR plugin_id = $4)";

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LiveOpener {
    pub plugin_id: String,
    pub opens: Value,
    pub creates: Value,
    pub assets_digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct OpenDefault {
    pub extension: String,
    pub plugin_id: String,
    pub is_for_all: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct DefaultFor<'a> {
    pub tenant: &'a str,
    pub person: Option<i64>,
    pub extension: &'a str,
    pub by: i64,
}

#[derive(Clone)]
pub struct FileOpeners {
    db: PgPool,
}

impl FileOpeners {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn of_apps(&self, scope: &str) -> CapabilityResult<Vec<LiveOpener>> {
        Ok(sqlx::query_as(OPENERS)
            .bind(scope)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn defaults(&self, tenant: &str, person: i64) -> CapabilityResult<Vec<OpenDefault>> {
        Ok(sqlx::query_as(DEFAULTS)
            .bind(tenant)
            .bind(person)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn for_all_of(&self, tenant: &str, plugin: &str) -> CapabilityResult<Vec<String>> {
        Ok(sqlx::query_scalar(DEFAULTS_FOR_ALL)
            .bind(tenant)
            .bind(plugin)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn set(&self, wanted: DefaultFor<'_>, plugin: &str) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query(SET)
            .bind(wanted.tenant)
            .bind(wanted.person)
            .bind(wanted.extension)
            .bind(plugin)
            .execute(&mut *tx)
            .await?;
        record(&mut tx, wanted, plugin, true).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn unset(
        &self,
        wanted: DefaultFor<'_>,
        only_of: Option<&str>,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query(UNSET)
            .bind(wanted.tenant)
            .bind(wanted.person)
            .bind(wanted.extension)
            .bind(only_of)
            .execute(&mut *tx)
            .await?;
        record(&mut tx, wanted, only_of.unwrap_or_default(), false).await?;
        tx.commit().await?;
        Ok(())
    }
}

async fn record(
    tx: &mut PgConnection,
    wanted: DefaultFor<'_>,
    plugin: &str,
    is_set: bool,
) -> CapabilityResult<()> {
    if wanted.person.is_some() {
        return Ok(());
    }
    let what = json!({ "extension": wanted.extension, "default": is_set });
    let action = "component.open_default";
    audit::record(tx, Some(wanted.by), action, plugin, what).await?;
    Ok(())
}
