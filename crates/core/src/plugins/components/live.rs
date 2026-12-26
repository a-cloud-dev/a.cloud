use crate::error::Result;
use crate::secret::unix_now;

use super::super::Plugins;

const UNBOUND: &str = include_str!("../../../sql/plugins/unbound_connection.sql");
const NOTE_DENIAL: &str = include_str!("../../../sql/plugins/note_component_denial.sql");
const DENIAL_AUDIT_WINDOW_SECONDS: i64 = 3600;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ComponentHop {
    pub provider: String,
    pub provider_digest: String,
    pub provider_blob_hash: String,
    pub provider_export: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum Unbound {
    Off,
    Refused,
    Missing,
}

impl Plugins {
    pub(crate) async fn note_component_denial(
        &self,
        scope: &str,
        generation: i64,
        consumer: &str,
        interface: &str,
    ) -> Result<()> {
        sqlx::query(NOTE_DENIAL)
            .bind(scope)
            .bind(consumer)
            .bind(interface)
            .bind(unix_now())
            .bind(DENIAL_AUDIT_WINDOW_SECONDS)
            .bind(generation.to_string())
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub(crate) async fn why_component_is_unbound(
        &self,
        scope: &str,
        generation: i64,
        consumer: &str,
        interface: &str,
    ) -> Result<Unbound> {
        Ok(sqlx::query_scalar(UNBOUND)
            .bind(scope)
            .bind(generation)
            .bind(consumer)
            .bind(interface)
            .fetch_one(&self.db)
            .await?)
    }

    pub async fn live_component_digest(
        &self,
        scope: &str,
        generation: i64,
        plugin: &str,
    ) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT digest FROM plugin_component_live_members
             WHERE scope = $1 AND generation = $2 AND plugin_id = $3",
        )
        .bind(scope)
        .bind(generation)
        .bind(plugin)
        .fetch_optional(&self.db)
        .await?)
    }
}
