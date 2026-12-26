use sqlx::PgConnection;

use super::super::Plugins;
use super::error::ComponentError;
use super::grants::ComponentGrant;

const ENCRYPTED: &str = "inbound";
const PLAIN: &str = "inbound-plain";
pub(super) const PORT_CAPABILITIES: [&str; 2] = [ENCRYPTED, PLAIN];

pub const fn port_capability(is_always_encrypted: bool) -> &'static str {
    if is_always_encrypted {
        ENCRYPTED
    } else {
        PLAIN
    }
}

pub fn is_port_capability(capability: &str) -> bool {
    PORT_CAPABILITIES.contains(&capability)
}

pub(super) fn taken_back_with<'a>(capability: &'a &'a str) -> &'a [&'a str] {
    if is_port_capability(capability) {
        &PORT_CAPABILITIES
    } else {
        std::slice::from_ref(capability)
    }
}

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
