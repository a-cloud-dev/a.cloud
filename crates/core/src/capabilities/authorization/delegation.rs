use sqlx::PgConnection;

use super::{Grantee, Resource, SHARE_ACTION, Standing, lock_resource};
use crate::capabilities::{CapabilityError, CapabilityResult};

const CURRENT: &str = "SELECT unnest(actions) FROM plugin_resource_shares
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND user_id IS NOT DISTINCT FROM $5 AND group_id IS NOT DISTINCT FROM $6
      AND everyone = $7";

const HAS_MANAGER: &str = "SELECT EXISTS (
    SELECT 1 FROM plugin_resource_shares s
    WHERE s.tenant = $1 AND s.plugin_id = $2 AND s.kind = $3 AND s.resource_id = $4
      AND $5 = ANY(s.actions)
      AND (s.everyone OR EXISTS (SELECT 1 FROM users u WHERE u.id = s.user_id AND NOT u.is_disabled)
           OR EXISTS (SELECT 1 FROM group_members m JOIN users u ON u.id = m.user_id
                      WHERE m.group_id = s.group_id AND NOT u.is_disabled)))";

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
    let may_manage = held.may(SHARE_ACTION);
    if may_manage && change.wanted.iter().chain(&current).all(|a| held.may(a)) {
        Ok(shared)
    } else {
        Err(CapabilityError::Denied)
    }
}

pub(super) async fn require_manager_left(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
) -> CapabilityResult<()> {
    if has_manager(connection, tenant, resource).await? {
        Ok(())
    } else {
        Err(CapabilityError::Conflict(
            "a shared resource keeps at least one person who may share it".into(),
        ))
    }
}

pub(super) async fn has_manager(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(HAS_MANAGER)
        .bind(tenant)
        .bind(&resource.owner)
        .bind(&resource.kind)
        .bind(&resource.id)
        .bind(SHARE_ACTION)
        .fetch_one(connection)
        .await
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
