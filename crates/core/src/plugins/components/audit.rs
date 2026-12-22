use std::collections::BTreeMap;

use serde_json::Value;
use sqlx::{PgConnection, types::Json};

use crate::identity::Outcome;
use crate::secret::unix_now;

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

fn text_details(details: Value) -> BTreeMap<String, String> {
    let Value::Object(fields) = details else {
        return BTreeMap::new();
    };
    fields
        .into_iter()
        .filter_map(|(key, value)| match value {
            Value::Null => None,
            Value::String(text) => Some((key, text)),
            other => Some((key, other.to_string())),
        })
        .collect()
}
