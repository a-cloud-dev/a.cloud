use sqlx::PgConnection;

use super::super::Plugins;
use super::error::ComponentError;
use super::grants::ComponentGrant;

pub const PORT_CAPABILITY: &str = "inbound";

const HOLDER: &str = include_str!("../../../sql/plugins/component_port_holder.sql");

pub(super) async fn require_free_port(
    tx: &mut PgConnection,
    grant: &ComponentGrant<'_>,
) -> Result<(), ComponentError> {
    let Some(port) = grant
        .resource
        .filter(|_| grant.capability == PORT_CAPABILITY)
    else {
        return Ok(());
    };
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

impl Plugins {
    pub async fn component_port_holder(
        &self,
        port: &str,
        asking: &str,
    ) -> crate::Result<Option<String>> {
        let holder: Option<(String, String)> = sqlx::query_as(HOLDER)
            .bind(port)
            .bind(asking)
            .fetch_optional(&self.db)
            .await?;
        Ok(holder.map(|(plugin, _)| plugin))
    }
}
