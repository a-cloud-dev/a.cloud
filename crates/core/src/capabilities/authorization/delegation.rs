use sqlx::PgConnection;

use super::{Grantee, Resource, SHARE_ACTION, Standing, lock_resource};
use crate::capabilities::{CapabilityError, CapabilityResult, Invocation};

const CURRENT: &str = "SELECT unnest(actions) FROM plugin_resource_shares
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND user_id IS NOT DISTINCT FROM $5 AND group_id IS NOT DISTINCT FROM $6
      AND everyone = $7";

const HAS_MANAGER: &str = "WITH held AS (
    SELECT user_id, group_id, everyone, actions FROM plugin_resource_shares
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4),
seeing AS (
    SELECT coalesce((SELECT d ->> 'to_see' FROM plugin_component_artifacts a,
            jsonb_array_elements(coalesce(a.manifest_json -> 'resources', '[]')) AS d
        WHERE a.plugin_id = $2 AND d ->> 'kind' = $3
            AND a.digest = coalesce($6, (SELECT m.digest FROM plugin_component_live_members m
                JOIN plugin_component_scopes c
                    ON c.scope = m.scope AND c.active_generation = m.generation
                WHERE m.plugin_id = $2
                ORDER BY m.scope = $1 DESC, m.scope LIMIT 1))
        LIMIT 1), 'view') AS action)
SELECT EXISTS (
    SELECT 1 FROM held s
    CROSS JOIN LATERAL (
        SELECT u.id FROM users u WHERE s.everyone
            AND u.deleted_at IS NULL AND ($7 OR NOT u.is_disabled)
        UNION ALL
        SELECT u.id FROM users u WHERE u.id = s.user_id
            AND u.deleted_at IS NULL AND ($7 OR NOT u.is_disabled)
        UNION ALL
        SELECT u.id FROM group_members m JOIN users u ON u.id = m.user_id
            WHERE m.group_id = s.group_id
            AND u.deleted_at IS NULL AND ($7 OR NOT u.is_disabled)
    ) AS person
    JOIN held v ON v.everyone OR v.user_id = person.id
        OR v.group_id IN (SELECT group_id FROM group_members WHERE user_id = person.id)
    WHERE $5 = ANY(s.actions) AND (SELECT action FROM seeing) = ANY(v.actions))";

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
    if managed.has_manager(connection).await? {
        Ok(())
    } else {
        Err(CapabilityError::Conflict(
            "a shared resource keeps at least one person who may share it".into(),
        ))
    }
}

pub(super) struct Managed<'a> {
    pub tenant: &'a str,
    pub resource: &'a Resource,
    pub digest: Option<&'a str>,
    pub counts_disabled: bool,
}

impl Managed<'_> {
    pub(super) async fn has_manager(
        &self,
        connection: &mut PgConnection,
    ) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(HAS_MANAGER)
            .bind(self.tenant)
            .bind(&self.resource.owner)
            .bind(&self.resource.kind)
            .bind(&self.resource.id)
            .bind(SHARE_ACTION)
            .bind(self.digest)
            .bind(self.counts_disabled)
            .fetch_one(connection)
            .await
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
