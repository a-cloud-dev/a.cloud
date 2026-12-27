use acloud_base::Tx;
use acloud_people::By;
use acloud_rights::{Connected, Given, Grant, connect, disconnect, give, take_back};
use sqlx::PgConnection;

use super::check_scope;
use super::error::ComponentError;
use super::generations::{bump_revision, lock_scope};
use super::resolve::ComponentEdge;

const COUNT_APPROVAL: &str =
    "UPDATE plugin_component_scopes SET approval_serial = approval_serial + 1 WHERE scope = $1";

#[derive(Clone, Copy)]
pub struct ComponentGrant<'a> {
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

    fn stored<'a>(&'a self, scope: &'a str) -> acloud_base::Result<Grant<'a>> {
        Ok(Grant {
            scope,
            app: self.plugin,
            capability: self.capability,
            resource: self.stored_resource()?,
        })
    }
}

#[derive(Clone, Copy)]
pub enum Change<'a> {
    Grant(ComponentGrant<'a>, &'a str),
    Revoke(ComponentGrant<'a>),
    Connect(&'a ComponentEdge),
    Disconnect(&'a ComponentEdge),
}

pub async fn permit(
    tx: &mut Tx,
    scope: &str,
    change: Change<'_>,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    check_scope(scope)?;
    let c = tx.conn().await?;
    by.administering(c).await?;
    lock_scope(c, scope).await?;
    match change {
        Change::Grant(grant, digest) => grant_on(c, scope, (&grant, digest), by).await?,
        Change::Revoke(grant) => take_back(c, &grant.stored(scope)?, by).await?,
        Change::Connect(edge) => connection(c, scope, (edge, true), by).await?,
        Change::Disconnect(edge) => connection(c, scope, (edge, false), by).await?,
    }
    Ok(())
}

async fn connection(
    tx: &mut PgConnection,
    scope: &str,
    (edge, is_wanted): (&ComponentEdge, bool),
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let has_changed = if is_wanted {
        connect_on(tx, scope, edge, by).await?
    } else {
        disconnect(tx, &edge.connection(scope), by).await?
    };
    if has_changed {
        bump_revision(tx, scope).await?;
    }
    Ok(())
}

pub(super) async fn connect_on(
    tx: &mut PgConnection,
    scope: &str,
    edge: &ComponentEdge,
    by: &By<'_>,
) -> Result<bool, ComponentError> {
    match connect(tx, &edge.connection(scope), by).await? {
        Connected::New => {
            sqlx::query(COUNT_APPROVAL).bind(scope).execute(tx).await?;
            Ok(true)
        }
        Connected::Already => Ok(false),
        Connected::Undeclared => Err(ComponentError::NotDeclared),
    }
}

pub(super) async fn grant_on(
    tx: &mut PgConnection,
    scope: &str,
    (grant, digest): (&ComponentGrant<'_>, &str),
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let stored = grant.stored(scope)?;
    match give(tx, &stored, digest, by).await? {
        Given::Done => Ok(()),
        Given::Unsupported => Err(ComponentError::UnsupportedCapability {
            capability: grant.capability.to_owned(),
        }),
        Given::Undeclared => Err(ComponentError::NotDeclared),
        Given::PortTaken(holder) => Err(ComponentError::PortTaken {
            port: grant.resource.unwrap_or_default().to_owned(),
            app: holder.name,
        }),
    }
}
