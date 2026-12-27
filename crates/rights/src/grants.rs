use acloud_base::Result;
use acloud_base::audit::{Event, Outcome, append, text_details};
use acloud_base::secret::unix_now;
use acloud_people::{Administrator, By};
use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::ports::{PortHolder, is_port_capability, reserve_port, taken_back_with};
use crate::refusals::{Refusal, remember};
use crate::sentences::is_known_capability;

const DECLARES: &str = include_str!("../sql/declares_capability.sql");

#[derive(Debug)]
pub enum Given {
    Done,
    Unsupported,
    Undeclared,
    PortTaken(PortHolder),
}

#[derive(Clone, Copy, Debug)]
pub struct Grant<'a> {
    pub scope: &'a str,
    pub app: &'a str,
    pub capability: &'a str,
    pub resource: &'a str,
}

impl Grant<'_> {
    fn resource_given(&self) -> Option<&str> {
        Some(self.resource).filter(|resource| !resource.is_empty())
    }

    fn refusal(&self) -> Refusal {
        Refusal::permission(self.app, self.capability, self.resource_given())
    }

    fn details(&self) -> Value {
        json!({
            "scope": self.scope,
            "capability": self.capability,
            "resource": self.resource_given(),
        })
    }
}

pub async fn give(
    tx: &mut PgConnection,
    grant: &Grant<'_>,
    digest: &str,
    by: &By<'_>,
) -> Result<Given> {
    let administrator = by.administering(tx).await?;
    if !is_known_capability(grant.capability) {
        return Ok(Given::Unsupported);
    }
    lock_scope(tx, grant.scope).await?;
    let is_declared: bool = sqlx::query_scalar(DECLARES)
        .bind(grant.app)
        .bind(digest)
        .bind(grant.capability)
        .bind(grant.resource)
        .fetch_one(&mut *tx)
        .await?;
    if !is_declared {
        return Ok(Given::Undeclared);
    }
    if is_port_capability(grant.capability)
        && !grant.resource.is_empty()
        && let Some(holder) = reserve_port(tx, grant.resource, grant.app).await?
    {
        return Ok(Given::PortTaken(holder));
    }
    let is_no_longer_refused = remember(tx, grant.scope, &grant.refusal(), true).await?;
    let added = sqlx::query(
        "INSERT INTO plugin_component_grants
         (scope, plugin_id, capability, resource, granted_by, granted_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (scope, plugin_id, capability, resource) DO NOTHING",
    )
    .bind(grant.scope)
    .bind(grant.app)
    .bind(grant.capability)
    .bind(grant.resource)
    .bind(administrator.id())
    .bind(unix_now())
    .execute(&mut *tx)
    .await?
    .rows_affected()
        != 0;
    if added || is_no_longer_refused {
        record(
            tx,
            administrator,
            "component.grant",
            grant.app,
            grant.details(),
        )
        .await?;
    }
    Ok(Given::Done)
}

pub async fn take_back(tx: &mut PgConnection, grant: &Grant<'_>, by: &By<'_>) -> Result<()> {
    let administrator = by.administering(tx).await?;
    lock_scope(tx, grant.scope).await?;
    let is_newly_refused = remember(tx, grant.scope, &grant.refusal(), false).await?;
    let removed: Vec<String> = sqlx::query_scalar(
        "DELETE FROM plugin_component_grants
         WHERE (scope, plugin_id, resource) = ($1, $2, $4) AND capability = ANY($3)
         RETURNING capability",
    )
    .bind(grant.scope)
    .bind(grant.app)
    .bind(taken_back_with(&grant.capability))
    .bind(grant.resource)
    .fetch_all(&mut *tx)
    .await?;
    if removed.is_empty() && !is_newly_refused {
        return Ok(());
    }
    let others: Vec<String> = removed
        .into_iter()
        .filter(|capability| capability != grant.capability)
        .collect();
    let mut details = grant.details();
    if !others.is_empty() {
        details["alsoTakenBack"] = others.join(", ").into();
    }
    record(
        tx,
        administrator,
        "component.revoke_grant",
        grant.app,
        details,
    )
    .await
}

pub async fn clear_grants(
    tx: &mut PgConnection,
    scope: &str,
    app: &str,
    by: &By<'_>,
) -> Result<()> {
    let administrator = by.administering(tx).await?;
    lock_scope(tx, scope).await?;
    let removed: Vec<String> = sqlx::query_scalar(
        "DELETE FROM plugin_component_grants WHERE scope = $1 AND plugin_id = $2
         RETURNING capability",
    )
    .bind(scope)
    .bind(app)
    .fetch_all(&mut *tx)
    .await?;
    if removed.is_empty() {
        return Ok(());
    }
    let details = json!({"scope": scope, "capabilities": removed.join(", ")});
    record(tx, administrator, "component.replace_grants", app, details).await
}

pub(crate) async fn lock_scope(tx: &mut PgConnection, scope: &str) -> Result<()> {
    sqlx::query("SELECT scope FROM plugin_component_scopes WHERE scope = $1 FOR UPDATE")
        .bind(scope)
        .execute(tx)
        .await?;
    Ok(())
}

pub(crate) async fn record(
    tx: &mut PgConnection,
    by: Administrator,
    action: &str,
    app: &str,
    details: Value,
) -> Result<()> {
    let event = Event::new(by.id(), action, Outcome::Ok)
        .about("component", app, app)
        .with(text_details(details));
    append(tx, &[event]).await
}
