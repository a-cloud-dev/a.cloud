use acloud_base::Tx;
use acloud_people::By;
use acloud_rights::{
    Grant, Refusal, decide, give, is_known_capability, is_port_capability, reserve_port, take_back,
};
use sqlx::PgConnection;

use super::check_scope;
use super::error::ComponentError;
use super::generations::lock_scope;

const DECLARES: &str = include_str!("../sql/component_declares_capability.sql");
const ALLOWS: &str = include_str!("../sql/component_capability.sql");

#[derive(Clone, Copy)]
pub struct ComponentGrant<'a> {
    pub scope: &'a str,
    pub plugin: &'a str,
    pub capability: &'a str,
    pub resource: Option<&'a str>,
}

impl ComponentGrant<'_> {
    fn stored_resource(&self) -> acloud_base::Result<&str> {
        match self.resource {
            Some("") => Err(acloud_base::Error::invalid(
                "resource",
                "use none, not empty",
            )),
            resource => Ok(resource.unwrap_or_default()),
        }
    }

    fn stored(&self) -> acloud_base::Result<Grant<'_>> {
        Ok(Grant {
            scope: self.scope,
            app: self.plugin,
            capability: self.capability,
            resource: self.stored_resource()?,
        })
    }
}

pub async fn holds(
    c: &mut PgConnection,
    scope: &str,
    generation: i64,
    plugin: &str,
    capability: &str,
    resource: Option<&str>,
) -> acloud_base::Result<bool> {
    if !is_known_capability(capability) {
        return Ok(false);
    }
    Ok(sqlx::query_scalar(ALLOWS)
        .bind(scope)
        .bind(generation)
        .bind(plugin)
        .bind(capability)
        .bind(resource.unwrap_or_default())
        .fetch_one(c)
        .await?)
}

pub async fn grant(
    tx: &mut Tx,
    grant: &ComponentGrant<'_>,
    digest: &str,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    check_scope(grant.scope)?;
    let c = tx.conn().await?;
    by.administering(c).await?;
    lock_scope(c, grant.scope).await?;
    grant_on(c, grant, digest, by).await?;
    let refusal = Refusal::permission(grant.plugin, grant.capability, grant.resource);
    decide(c, grant.scope, &refusal, true, by).await?;
    Ok(())
}

pub async fn revoke(
    tx: &mut Tx,
    grant: &ComponentGrant<'_>,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    check_scope(grant.scope)?;
    let stored = grant.stored()?;
    let c = tx.conn().await?;
    by.administering(c).await?;
    lock_scope(c, grant.scope).await?;
    take_back(c, &stored, by).await?;
    Ok(())
}

pub(super) async fn grant_on(
    tx: &mut PgConnection,
    grant: &ComponentGrant<'_>,
    digest: &str,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    if !is_known_capability(grant.capability) {
        return Err(ComponentError::UnsupportedCapability {
            capability: grant.capability.to_owned(),
        });
    }
    let stored = grant.stored()?;
    let is_declared: bool = sqlx::query_scalar(DECLARES)
        .bind(grant.plugin)
        .bind(digest)
        .bind(grant.capability)
        .bind(stored.resource)
        .fetch_one(&mut *tx)
        .await?;
    if !is_declared {
        return Err(ComponentError::NotDeclared);
    }
    require_free_port(tx, &stored).await?;
    give(tx, &stored, by).await?;
    Ok(())
}

async fn require_free_port(tx: &mut PgConnection, grant: &Grant<'_>) -> Result<(), ComponentError> {
    if !is_port_capability(grant.capability) || grant.resource.is_empty() {
        return Ok(());
    }
    match reserve_port(tx, grant.resource, grant.app).await? {
        Some(holder) => Err(ComponentError::PortTaken {
            port: grant.resource.to_owned(),
            app: holder.name,
        }),
        None => Ok(()),
    }
}
