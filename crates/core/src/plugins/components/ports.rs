use acloud_rights::is_port_capability;
use sqlx::PgConnection;

use super::error::ComponentError;
use super::grants::ComponentGrant;

const HOLDER: &str = include_str!("../../../sql/plugins/component_port_holder.sql");

pub(super) async fn require_free_port(
    tx: &mut PgConnection,
    grant: &ComponentGrant<'_>,
) -> Result<(), ComponentError> {
    let Some(port) = grant
        .resource
        .filter(|_| is_port_capability(grant.capability))
    else {
        return Ok(());
    };
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('acloud_port ' || $1, 0))")
        .bind(port)
        .execute(&mut *tx)
        .await?;
    let holder: Option<(String, String)> = sqlx::query_as(HOLDER)
        .bind(port)
        .bind(grant.plugin)
        .fetch_optional(tx)
        .await?;
    match holder {
        Some((_, app)) => Err(ComponentError::PortTaken {
            port: port.to_owned(),
            app,
        }),
        None => Ok(()),
    }
}

pub async fn port_holder(
    c: &mut PgConnection,
    port: &str,
    asking: &str,
) -> crate::Result<Option<String>> {
    let holder: Option<(String, String)> = sqlx::query_as(HOLDER)
        .bind(port)
        .bind(asking)
        .fetch_optional(c)
        .await?;
    Ok(holder.map(|(plugin, _)| plugin))
}
