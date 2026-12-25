use serde_json::json;
use sqlx::PgConnection;

use super::SqlHost;
use super::roles::{find_store, lock_plugin, run};
use crate::capabilities::{CapabilityError, CapabilityResult};
use crate::plugins::commit_rights;
use crate::secret::unix_now;

const RECORD: &str = include_str!("../../../sql/plugins/record_component_audit.sql");

async fn login_roles(
    connection: &mut PgConnection,
    plugin: &str,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT role_name FROM plugin_sql_logins WHERE plugin_id = $1")
        .bind(plugin)
        .fetch_all(connection)
        .await
}

const SERVICE_DATA: [&str; 12] = [
    "DELETE FROM plugin_work WHERE plugin_id = $1",
    "DELETE FROM plugin_job_schedules WHERE plugin_id = $1",
    "DELETE FROM suite_notifications WHERE app = $1 AND plugin_tenant IS NOT NULL",
    "DELETE FROM notification_preferences WHERE app = $1",
    "DELETE FROM search_doc WHERE kind = 9
        AND ref_id IN (SELECT id FROM plugin_search_entries WHERE plugin_id = $1)",
    "DELETE FROM plugin_search_entries WHERE plugin_id = $1",
    "DELETE FROM plugin_blobs WHERE plugin_id = $1",
    "DELETE FROM plugin_file_grants WHERE plugin_id = $1",
    "DELETE FROM plugin_secrets WHERE plugin_id = $1",
    "DELETE FROM plugin_keys WHERE plugin_id = $1",
    "DELETE FROM plugin_servers WHERE plugin_id = $1",
    "DELETE FROM plugin_webhooks WHERE plugin_id = $1",
];

async fn forget_services(tx: &mut PgConnection, plugin: &str) -> Result<(), sqlx::Error> {
    for statement in SERVICE_DATA {
        sqlx::query(statement)
            .bind(plugin)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

impl SqlHost {
    pub async fn purge(&self, plugin: &str, operator: i64) -> CapabilityResult<()> {
        self.forget(plugin).await;
        let mut tx = self.inner.owner.begin().await?;
        let is_operator: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND is_admin AND NOT is_disabled)",
        )
        .bind(operator)
        .fetch_one(&mut *tx)
        .await?;
        if !is_operator {
            return Err(CapabilityError::Denied);
        }
        lock_plugin(&mut tx, plugin).await?;
        forget_services(&mut tx, plugin).await?;
        let Some(store) = find_store(&mut tx, plugin).await? else {
            commit_rights(tx).await?;
            return Ok(());
        };
        let mut roles = login_roles(&mut tx, plugin).await?;
        roles.push(store.migrator_role);
        roles.push(store.owner_role);
        let mut statements = vec![format!("DROP SCHEMA \"{}\" CASCADE", store.schema_name)];
        for role in roles {
            statements.push(format!("DROP OWNED BY \"{role}\""));
            statements.push(format!("DROP ROLE \"{role}\""));
        }
        run(&mut tx, &statements).await?;
        sqlx::query("DELETE FROM plugin_live_documents WHERE plugin_id = $1")
            .bind(plugin)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM plugin_resources WHERE plugin_id = $1")
            .bind(plugin)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM plugin_sql_schemas WHERE plugin_id = $1")
            .bind(plugin)
            .execute(&mut *tx)
            .await?;
        sqlx::query(RECORD)
            .bind(unix_now())
            .bind(operator)
            .bind("component.purge_data")
            .bind("ok")
            .bind(plugin)
            .bind(json!({}))
            .execute(&mut *tx)
            .await?;
        commit_rights(tx).await?;
        Ok(())
    }
}
