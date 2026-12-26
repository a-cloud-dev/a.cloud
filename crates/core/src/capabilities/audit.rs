use serde_json::Value;
use sqlx::{PgConnection, types::Json};

use acloud_base::audit::text_details;

use crate::secret::unix_now;

const RECORD: &str = include_str!("../../sql/plugins/record_component_audit.sql");

pub(super) async fn record(
    tx: &mut PgConnection,
    actor: Option<i64>,
    action: &str,
    plugin: &str,
    details: Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(RECORD)
        .bind(unix_now())
        .bind(actor)
        .bind(action)
        .bind(acloud_base::audit::Outcome::Ok.as_str())
        .bind(plugin)
        .bind(Json(text_details(details)))
        .execute(tx)
        .await?;
    Ok(())
}
