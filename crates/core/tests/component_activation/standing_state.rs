use crate::support::{SCOPE, TestResult, World};

pub async fn state(world: &World) -> TestResult<String> {
    Ok(sqlx::query_scalar(
        "SELECT concat_ws(' ',
             (SELECT string_agg(id || enabled, ',' ORDER BY id) FROM plugins),
             (SELECT revision || '/' || active_generation FROM plugin_component_scopes WHERE scope = $1),
             (SELECT count(*) FROM plugin_component_authorities),
             (SELECT count(*) FROM plugin_component_refusals),
             (SELECT count(*) FROM plugin_registries))",
    )
    .bind(SCOPE)
    .fetch_one(&world.db)
    .await?)
}
