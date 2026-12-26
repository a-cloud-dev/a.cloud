use sqlx::PgConnection;

use crate::error::Result;

pub async fn digest_of(
    c: &mut PgConnection,
    scope: &str,
    generation: i64,
    plugin: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT digest FROM plugin_component_live_members
         WHERE scope = $1 AND generation = $2 AND plugin_id = $3",
    )
    .bind(scope)
    .bind(generation)
    .bind(plugin)
    .fetch_optional(c)
    .await?)
}
