use sqlx::PgConnection;

use super::{CapabilityError, CapabilityResult, Invocation};

const ALLOWS: &str = include_str!("../../sql/plugins/platform_grant.sql");
const SERVES: &str = include_str!("../../sql/plugins/platform_member.sql");
const HOST_ALLOWED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_live_members m
    JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND g.capability = 'http' AND g.resource = $5
      AND coalesce(m.manifest_json -> 'capabilities' -> 'http' ? $5, false))";

pub const FREE_INTERFACES: [&str; 4] = [
    "acloud:platform/log",
    "acloud:platform/types",
    "acloud:platform/transactions",
    "acloud:platform/peers",
];

pub async fn require(
    c: &mut PgConnection,
    by: &Invocation,
    interface: &str,
) -> CapabilityResult<()> {
    let capability = interface.split('@').next().unwrap_or(interface);
    let is_free = FREE_INTERFACES.contains(&capability);
    let statement = if is_free { SERVES } else { ALLOWS };
    let mut query = sqlx::query_scalar(statement)
        .bind(&by.scope)
        .bind(by.generation)
        .bind(&by.plugin)
        .bind(&by.digest);
    if !is_free {
        query = query.bind(capability);
    }
    let allowed: bool = query.fetch_one(c).await?;
    if allowed {
        Ok(())
    } else {
        Err(CapabilityError::Denied)
    }
}

pub async fn require_host(
    c: &mut PgConnection,
    by: &Invocation,
    host: &str,
) -> CapabilityResult<()> {
    let is_approved: bool = sqlx::query_scalar(HOST_ALLOWED)
        .bind(&by.scope)
        .bind(by.generation)
        .bind(&by.plugin)
        .bind(&by.digest)
        .bind(host)
        .fetch_one(c)
        .await?;
    if is_approved {
        Ok(())
    } else {
        Err(CapabilityError::Denied)
    }
}
