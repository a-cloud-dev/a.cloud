use acloud_base::notices::forget_app;
use acloud_base::{Db, Tx};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_rights::audit::record_by;
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};
use acloud_store::Stores;
use serde_json::json;
use sqlx::PgConnection;

use crate::search::indexing::forget_entries;

const ENTRIES: &str = "SELECT id FROM plugin_search_entries WHERE plugin_id = $1";

pub(crate) const FORGET: [&str; 14] = [
    "DELETE FROM plugin_live_members WHERE plugin_id = $1",
    "DELETE FROM plugin_live_documents WHERE plugin_id = $1",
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
    "DELETE FROM plugin_open_defaults WHERE plugin_id = $1",
];

async fn forget_capabilities(tx: &mut Tx, app: &str, by: &By<'_>) -> CapabilityResult<()> {
    let entries: Vec<i64> = sqlx::query_scalar(ENTRIES)
        .bind(app)
        .fetch_all(tx.conn().await?)
        .await?;
    forget_entries(tx, &entries).await?;
    let c = tx.conn().await?;
    for statement in FORGET {
        sqlx::query(statement).bind(app).execute(&mut *c).await?;
    }
    acloud_mail::forget_app(c, app).await?;
    forget_app(c, app).await?;
    acloud_core::confirmations::forget_app(c, app).await?;
    acloud_rights::forget_app(c, app, by).await?;
    Ok(())
}

async fn require_left(c: &mut PgConnection, app: &str) -> CapabilityResult<()> {
    if acloud_apps::installed_app(c, app).await?.is_some() {
        return Err(CapabilityError::Conflict("remove the app first".into()));
    }
    let left = acloud_apps::left_behind(c).await?;
    if left.iter().any(|left| left.id == app) {
        Ok(())
    } else {
        Err(CapabilityError::NotFound)
    }
}

pub async fn purge_app(
    cloud: &Cloud,
    stores: &Stores,
    app: &str,
    by: &By<'_>,
) -> CapabilityResult<()> {
    stores.close(app).await;
    let mut tx = Db::new(cloud.owner.clone()).begin();
    let c = tx.conn().await?;
    let administrator = by.administering(c).await?;
    acloud_store::lock_app(c, app).await?;
    require_left(c, app).await?;
    tx.change_much().await?;
    forget_capabilities(&mut tx, app, by).await?;
    acloud_apps::forget(&mut tx, app, by).await?;
    acloud_store::forget(&mut tx, app).await?;
    let c = tx.conn().await?;
    record_by(c, administrator, "component.purge_data", app, json!({})).await?;
    tx.commit().await?;
    Ok(())
}
