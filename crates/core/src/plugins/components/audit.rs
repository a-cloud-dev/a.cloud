use serde_json::Value;
use sqlx::{PgConnection, types::Json};

use crate::secret::unix_now;
use acloud_base::audit::{Outcome, text_details};

const RECORD: &str = include_str!("../../../sql/plugins/record_component_audit.sql");

pub(super) async fn record(
    tx: &mut PgConnection,
    actor: Option<i64>,
    action: &str,
    object: &str,
    details: Value,
) -> crate::Result<()> {
    sqlx::query(RECORD)
        .bind(unix_now())
        .bind(actor)
        .bind(action)
        .bind(Outcome::Ok.as_str())
        .bind(object)
        .bind(Json(text_details(details)))
        .execute(tx)
        .await?;
    Ok(())
}
