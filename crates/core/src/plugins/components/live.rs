use crate::error::Result;
use crate::secret::unix_now;

use super::super::Plugins;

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
}
