use acloud_base::Tx;
use acloud_people::By;
use acloud_rights::{
    Connected, Grant, Refusal, connect, decide, disconnect, give, is_known_capability,
    is_port_capability, reserve_port, take_back,
};
use sqlx::PgConnection;

use super::check_scope;
use super::error::ComponentError;
use super::generations::{bump_revision, lock_scope};
use super::resolve::ComponentEdge;

const DECLARES: &str = include_str!("../sql/component_declares_capability.sql");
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
        Change::Grant(grant, digest) => {
            grant_on(c, scope, (&grant, digest), by).await?;
            let refusal = Refusal::permission(grant.plugin, grant.capability, grant.resource);
            decide(c, scope, &refusal, true, by).await?;
        }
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
    lock_apps(tx, edge).await?;
    let connection = edge.connection(scope);
    let has_changed = if is_wanted {
        decide(tx, scope, &connection.refusal(), true, by).await?;
        connect_on(tx, scope, edge, by).await?
    } else {
        disconnect(tx, &connection, by).await?
    };
    if has_changed {
        bump_revision(tx, scope).await?;
    }
    Ok(())
}

async fn lock_apps(tx: &mut PgConnection, edge: &ComponentEdge) -> acloud_base::Result<()> {
    sqlx::query("SELECT id FROM plugins WHERE id IN ($1, $2) ORDER BY id FOR SHARE")
        .bind(&edge.consumer)
        .bind(&edge.provider)
        .fetch_all(tx)
        .await?;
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
    if !is_known_capability(grant.capability) {
        return Err(ComponentError::UnsupportedCapability {
            capability: grant.capability.to_owned(),
        });
    }
    let stored = grant.stored(scope)?;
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
