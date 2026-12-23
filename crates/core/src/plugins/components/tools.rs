use serde_json::Value;

use crate::Result;

use super::super::Plugins;

const OFFERED: &str = include_str!("../../../sql/plugins/offered_tools.sql");

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct OfferingApp {
    #[sqlx(rename = "plugin_id")]
    pub plugin: String,
    pub digest: String,
    #[sqlx(rename = "manifest_json")]
    pub manifest: Value,
}

impl Plugins {
    pub async fn offering_apps(
        &self,
        scope: &str,
        generation: i64,
        capability: &str,
    ) -> Result<Vec<OfferingApp>> {
        Ok(sqlx::query_as(OFFERED)
            .bind(scope)
            .bind(generation)
            .bind(capability)
            .fetch_all(&self.db)
            .await?)
    }
}
