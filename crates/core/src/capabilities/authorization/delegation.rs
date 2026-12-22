use sqlx::PgConnection;

use super::{Grantee, Resource, SHARE_ACTION, lock_resource};
use crate::capabilities::{CapabilityError, CapabilityResult};

const HELD: &str = "SELECT DISTINCT unnest(actions) FROM plugin_resource_shares
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND (user_id = $5
           OR group_id IN (SELECT group_id FROM group_members WHERE user_id = $5))";

const CURRENT: &str = "SELECT unnest(actions) FROM plugin_resource_shares
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND user_id IS NOT DISTINCT FROM $5 AND group_id IS NOT DISTINCT FROM $6";

pub(super) struct Change<'a> {
    pub user: i64,
    pub grantee: Grantee,
    pub wanted: &'a [String],
}

fn within(actions: &[String], held: &[String]) -> bool {
    actions.iter().all(|action| held.contains(action))
}

pub(super) async fn require_may_change(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    change: &Change<'_>,
) -> CapabilityResult<()> {
    if lock_resource(connection, tenant, resource).await? == Some(change.user) {
        return Ok(());
    }
    let current = current_actions(connection, tenant, resource, change.grantee).await?;
    let is_own = change.grantee == Grantee::User(change.user);
    if is_own && !current.is_empty() && within(change.wanted, &current) {
        return Ok(());
    }
    let held = held_actions(connection, tenant, resource, change.user).await?;
    let may_manage = held.iter().any(|action| action == SHARE_ACTION);
    if may_manage && within(change.wanted, &held) && within(&current, &held) {
        Ok(())
    } else {
        Err(CapabilityError::Denied)
    }
}

async fn held_actions(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    user: i64,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(HELD)
        .bind(tenant)
        .bind(&resource.owner)
        .bind(&resource.kind)
        .bind(&resource.id)
        .bind(user)
        .fetch_all(connection)
        .await
}

async fn current_actions(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    grantee: Grantee,
) -> Result<Vec<String>, sqlx::Error> {
    let (to_user, to_group) = grantee.columns();
    sqlx::query_scalar(CURRENT)
        .bind(tenant)
        .bind(&resource.owner)
        .bind(&resource.kind)
        .bind(&resource.id)
        .bind(to_user)
        .bind(to_group)
        .fetch_all(connection)
        .await
}
