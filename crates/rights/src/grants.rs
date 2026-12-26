use acloud_base::Result;
use acloud_base::audit::{Event, Outcome, append, text_details};
use acloud_base::secret::unix_now;
use acloud_people::{Administrator, By};
use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::ports::taken_back_with;
use crate::refusals::{Refusal, decide};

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

pub async fn give(tx: &mut PgConnection, grant: &Grant<'_>, by: &By<'_>) -> Result<()> {
    let administrator = by.administering(tx).await?;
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
    if added {
        record(
            tx,
            administrator,
            "component.grant",
            grant.app,
            grant.details(),
        )
        .await?;
    }
    Ok(())
}

pub async fn take_back(tx: &mut PgConnection, grant: &Grant<'_>, by: &By<'_>) -> Result<()> {
    let administrator = by.administering(tx).await?;
    decide(tx, grant.scope, &grant.refusal(), false, by).await?;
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
    if removed.is_empty() {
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

pub async fn forget_of_app(
    tx: &mut PgConnection,
    scope: &str,
    app: &str,
    by: &By<'_>,
) -> Result<()> {
    by.administering(tx).await?;
    sqlx::query("DELETE FROM plugin_component_grants WHERE scope = $1 AND plugin_id = $2")
        .bind(scope)
        .bind(app)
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
