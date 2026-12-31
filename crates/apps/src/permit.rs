use acloud_base::Tx;
use acloud_people::{Administrator, By};
use acloud_rights::{Connected, Given, Grant, connect, disconnect, give, refusals, take_back};
use sqlx::PgConnection;

use super::check_scope;
use super::door::enter;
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

impl Change<'_> {
    const fn app(&self) -> &str {
        match self {
            Self::Grant(grant, _) | Self::Revoke(grant) => grant.plugin,
            Self::Connect(edge) | Self::Disconnect(edge) => edge.consumer.as_str(),
        }
    }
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

    pub(super) fn stored<'a>(&'a self, scope: &'a str) -> acloud_base::Result<Grant<'a>> {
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
    let entered = enter(c, change.app(), by).await?;
    if matches!(change, Change::Grant(..) | Change::Connect(_)) {
        entered.require_approval(|| change.app().to_owned())?;
    }
    permit_on(c, scope, change, entered.by).await
}

pub(super) async fn permit_on(
    c: &mut PgConnection,
    scope: &str,
    change: Change<'_>,
    by: Administrator<'_>,
) -> Result<(), ComponentError> {
    lock_scope(c, scope).await?;
    let refused = refusals(c, scope).await?;
    let is_rewired = match change {
        Change::Grant(grant, digest) => {
            grant_on(c, scope, (&grant, digest), by).await?;
            false
        }
        Change::Revoke(grant) => {
            take_back(c, &grant.stored(scope)?, by).await?;
            false
        }
        Change::Connect(edge) => connect_on(c, scope, edge, by).await?,
        Change::Disconnect(edge) => disconnect(c, &edge.connection(scope), by).await?,
    };
    if is_rewired || refusals(c, scope).await? != refused {
        bump_revision(c, scope).await?;
    }
    Ok(())
}

pub(super) async fn connect_on(
    tx: &mut PgConnection,
    scope: &str,
    edge: &ComponentEdge,
    by: Administrator<'_>,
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
    by: Administrator<'_>,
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
