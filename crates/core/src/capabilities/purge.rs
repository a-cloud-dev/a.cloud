use acloud_base::notices::forget_app;
use acloud_base::{Db, Tx};
use acloud_store::Stores;
use serde_json::json;
use sqlx::PgConnection;

use super::indexing::forget_entries;
use super::{CapabilityError, CapabilityResult};
use crate::Cloud;
use crate::plugins::commit_rights_of;
use crate::secret::unix_now;

const ENTRIES: &str = "SELECT id FROM plugin_search_entries WHERE plugin_id = $1";
const RECORD: &str = include_str!("../../sql/plugins/record_component_audit.sql");

pub(crate) const APP_DATA: [&str; 17] = [
    "DELETE FROM plugin_work WHERE plugin_id = $1",
    "DELETE FROM plugin_job_schedules WHERE plugin_id = $1",
    "DELETE FROM plugin_search_entries WHERE plugin_id = $1",
    "DELETE FROM plugin_blobs WHERE plugin_id = $1",
    "DELETE FROM plugin_file_grants WHERE plugin_id = $1",
    "DELETE FROM plugin_secrets WHERE plugin_id = $1",
    "DELETE FROM plugin_keys WHERE plugin_id = $1",
    "DELETE FROM plugin_servers WHERE plugin_id = $1",
    "DELETE FROM plugin_webhooks WHERE plugin_id = $1",
    "DELETE FROM plugin_component_settings WHERE plugin_id = $1",
    "DELETE FROM plugin_file_seen WHERE plugin_id = $1",
    "DELETE FROM plugin_live_members WHERE plugin_id = $1",
    "DELETE FROM plugin_live_documents WHERE plugin_id = $1",
    "DELETE FROM plugin_resources WHERE plugin_id = $1",
    "DELETE FROM plugin_open_defaults WHERE plugin_id = $1",
    "DELETE FROM outgoing_messages WHERE plugin_id = $1",
    "DELETE FROM plugin_data_owners WHERE plugin_id = $1",
];

async fn forget_services(tx: &mut Tx, plugin: &str) -> crate::Result<()> {
    let entries: Vec<i64> = sqlx::query_scalar(ENTRIES)
        .bind(plugin)
        .fetch_all(tx.conn().await?)
        .await?;
    forget_entries(tx, &entries).await?;
    let c = tx.conn().await?;
    for statement in APP_DATA {
        sqlx::query(statement).bind(plugin).execute(&mut *c).await?;
    }
    forget_app(c, plugin).await
}

pub async fn purge_app(
    cloud: &Cloud,
    stores: &Stores,
    app: &str,
    operator: i64,
) -> CapabilityResult<()> {
    stores.close(app).await;
    let mut tx = Db::new(cloud.owner.clone()).begin();
    let connection = tx.conn().await?;
    let is_operator: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND is_admin AND NOT is_disabled)",
    )
    .bind(operator)
    .fetch_one(&mut *connection)
    .await?;
    if !is_operator {
        return Err(CapabilityError::Denied);
    }
    acloud_store::lock_app(connection, app).await?;
    refuse_installed(connection, app).await?;
    refuse_unless_removed(connection, app).await?;
    forget_services(&mut tx, app).await?;
    acloud_store::forget(&mut tx, app).await?;
    record_purge(tx.conn().await?, app, operator).await?;
    commit_rights_of(tx).await?;
    Ok(())
}

async fn refuse_installed(tx: &mut PgConnection, plugin: &str) -> CapabilityResult<()> {
    let is_installed: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM plugins WHERE id = $1)")
            .bind(plugin)
            .fetch_one(tx)
            .await?;
    if is_installed {
        Err(CapabilityError::Conflict("remove the app first".into()))
    } else {
        Ok(())
    }
}

async fn refuse_unless_removed(tx: &mut PgConnection, plugin: &str) -> CapabilityResult<()> {
    let is_left: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM plugin_data_owners
             WHERE plugin_id = $1 AND removed_at IS NOT NULL)",
    )
    .bind(plugin)
    .fetch_one(tx)
    .await?;
    if is_left {
        Ok(())
    } else {
        Err(CapabilityError::NotFound)
    }
}

async fn record_purge(tx: &mut PgConnection, plugin: &str, operator: i64) -> CapabilityResult<()> {
    sqlx::query(RECORD)
        .bind(unix_now())
        .bind(operator)
        .bind("component.purge_data")
        .bind("ok")
        .bind(plugin)
        .bind(json!({}))
        .execute(tx)
        .await?;
    Ok(())
}
