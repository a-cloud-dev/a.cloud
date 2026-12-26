use sqlx::PgConnection;

use super::managed::Managed;
use super::{Grantee, Resource, Standing, lock_resource, unavailable};
use crate::capabilities::{CapabilityError, CapabilityResult, Invocation};

const CURRENT: &str = "SELECT unnest(actions) FROM plugin_resource_shares
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND user_id IS NOT DISTINCT FROM $5 AND group_id IS NOT DISTINCT FROM $6
      AND everyone = $7";

pub(super) struct Change<'a> {
    pub user: i64,
    pub grantee: Grantee,
    pub wanted: &'a [String],
}

pub(super) async fn require_may_change(
    connection: &mut PgConnection,
    standing: &Standing<'_>,
    change: &Change<'_>,
) -> CapabilityResult<bool> {
    let shared = lock_resource(connection, standing.tenant, standing.resource).await?;
    let current = current_actions(
        connection,
        standing.tenant,
        standing.resource,
        change.grantee,
    )
    .await?;
    let is_own = change.grantee == Grantee::User(change.user);
    if is_own && !current.is_empty() && change.wanted.iter().all(|a| current.contains(a)) {
        return Ok(shared);
    }
    let held = standing.held(connection, change.user).await?;
    if held.may_manage() && held.may_all(change.wanted.iter().chain(&current)) {
        Ok(shared)
    } else {
        Err(CapabilityError::Denied)
    }
}

pub(super) async fn require_manager_left(
    connection: &mut PgConnection,
    invocation: &Invocation,
    resource: &Resource,
) -> CapabilityResult<()> {
    let managed = Managed {
        tenant: &invocation.tenant,
        resource,
        digest: Some(&invocation.digest),
        counts_disabled: false,
    };
    if managed.has_manager(connection).await.map_err(unavailable)? {
        Ok(())
    } else {
        Err(CapabilityError::Conflict(
            "a shared resource keeps at least one person who may share it".into(),
        ))
    }
}

async fn current_actions(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    grantee: Grantee,
) -> Result<Vec<String>, sqlx::Error> {
    let (to_user, to_group, to_everyone) = grantee.columns();
    sqlx::query_scalar(CURRENT)
        .bind(tenant)
        .bind(&resource.owner)
        .bind(&resource.kind)
        .bind(&resource.id)
        .bind(to_user)
        .bind(to_group)
        .bind(to_everyone)
        .fetch_all(connection)
        .await
}
