use serde_json::Value;
use sqlx::PgConnection;

use crate::Result;

const OFFERED: &str = include_str!("../../../sql/plugins/offered_tools.sql");

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct OfferingApp {
    #[sqlx(rename = "plugin_id")]
    pub plugin: String,
    pub digest: String,
    #[sqlx(rename = "manifest_json")]
    pub manifest: Value,
}

pub async fn offering_apps(
    c: &mut PgConnection,
    scope: &str,
    generation: i64,
    capability: &str,
) -> Result<Vec<OfferingApp>> {
    Ok(sqlx::query_as(OFFERED)
        .bind(scope)
        .bind(generation)
        .bind(capability)
        .fetch_all(c)
        .await?)
}
