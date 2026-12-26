use serde_json::json;

use super::audit::record;
use super::secrets::checked;
use super::settings::require_operator;
use super::{Capabilities, CapabilityError, CapabilityResult};
use crate::plugins::Plugins;

const MADE: &str = "SELECT tenant, name, public, created_at / 1000000 AS created_at
    FROM plugin_keys WHERE plugin_id = $1 ORDER BY name, tenant";
const DELETE: &str = "DELETE FROM plugin_keys
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3";

#[derive(Debug, sqlx::FromRow)]
pub struct MadeKey {
    pub tenant: String,
    pub name: String,
    pub public: String,
    pub created_at: i64,
}

impl Plugins {
    pub async fn component_keys(&self, plugin: &str) -> crate::Result<Vec<MadeKey>> {
        Ok(sqlx::query_as(MADE)
            .bind(plugin)
            .fetch_all(&self.db)
            .await?)
    }
}

impl Capabilities {
    pub async fn delete_key(
        &self,
        (tenant, plugin, name): (&str, &str, &str),
        operator: i64,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        require_operator(&mut tx, operator).await?;
        let deleted = sqlx::query(DELETE)
            .bind(tenant)
            .bind(plugin)
            .bind(checked(name)?)
            .execute(&mut *tx)
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(CapabilityError::NotFound);
        }
        let details = json!({ "tenant": tenant, "name": name });
        record(
            &mut tx,
            Some(operator),
            "component.key_delete",
            plugin,
            details,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
