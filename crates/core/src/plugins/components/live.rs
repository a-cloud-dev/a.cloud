use serde_json::Value;

use crate::error::Result;
use crate::secret::unix_now;

use super::super::Plugins;

const HOP: &str = include_str!("../../../sql/plugins/component_hop.sql");
const PROVIDER_OFF: &str = include_str!("../../../sql/plugins/component_provider_off.sql");
const NOTE_DENIAL: &str = include_str!("../../../sql/plugins/note_component_denial.sql");
const DENIAL_AUDIT_WINDOW_SECONDS: i64 = 3600;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ComponentHop {
    pub provider: String,
    pub provider_digest: String,
    pub provider_blob_hash: String,
    pub provider_export: String,
}

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct LiveComponent {
    #[sqlx(rename = "plugin_id")]
    pub plugin: String,
    pub digest: String,
    pub blob_hash: String,
    #[sqlx(rename = "manifest_json")]
    pub manifest: Value,
}

impl Plugins {
    pub async fn component_hop(
        &self,
        scope: &str,
        generation: i64,
        consumer: &str,
        interface: &str,
    ) -> Result<Option<ComponentHop>> {
        let hop = sqlx::query_as(HOP)
            .bind(scope)
            .bind(generation)
            .bind(consumer)
            .bind(interface)
            .fetch_optional(&self.db)
            .await?;
        if hop.is_none() {
            sqlx::query(NOTE_DENIAL)
                .bind(scope)
                .bind(consumer)
                .bind(interface)
                .bind(unix_now())
                .bind(DENIAL_AUDIT_WINDOW_SECONDS)
                .bind(generation.to_string())
                .execute(&self.db)
                .await?;
        }
        Ok(hop)
    }

    pub async fn is_component_provider_off(
        &self,
        scope: &str,
        generation: i64,
        consumer: &str,
        interface: &str,
    ) -> Result<bool> {
        Ok(sqlx::query_scalar(PROVIDER_OFF)
            .bind(scope)
            .bind(generation)
            .bind(consumer)
            .bind(interface)
            .fetch_one(&self.db)
            .await?)
    }

    pub async fn live_component(
        &self,
        scope: &str,
        generation: i64,
        plugin: &str,
    ) -> Result<Option<LiveComponent>> {
        Ok(sqlx::query_as(
            "SELECT plugin_id, digest, blob_hash, manifest_json FROM plugin_component_live_members
             WHERE scope = $1 AND generation = $2 AND plugin_id = $3",
        )
        .bind(scope)
        .bind(generation)
        .bind(plugin)
        .fetch_optional(&self.db)
        .await?)
    }
}
