use crate::identity::met;
use sqlx::PgConnection;

use super::{Grantee, Resource, ResourceShare};
use crate::{Error, Result};
use acloud_base::secret::unix_now;

pub const MAX_SHARES_PER_RESOURCE: i64 = 200;
pub(super) const UNKNOWN_GRANTEE: &str = "unknown grantee";

async fn require_room(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    grantee: Grantee,
) -> Result<()> {
    let (to_user, to_group, to_everyone) = grantee.columns();
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND NOT is_disabled)
             OR EXISTS (SELECT 1 FROM groups WHERE id = $2) OR $3",
    )
    .bind(to_user)
    .bind(to_group)
    .bind(to_everyone)
    .fetch_one(&mut *connection)
    .await?;
    if !exists {
        return Err(Error::Invalid(UNKNOWN_GRANTEE.into()));
    }
    let (count, is_change): (i64, bool) = sqlx::query_as(
        "SELECT count(*), coalesce(bool_or(user_id IS NOT DISTINCT FROM $5
                                       AND group_id IS NOT DISTINCT FROM $6
                                       AND everyone = $7), false)
         FROM plugin_resource_shares
         WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4",
    )
    .bind(tenant)
    .bind(&resource.owner)
    .bind(&resource.kind)
    .bind(&resource.id)
    .bind(to_user)
    .bind(to_group)
    .bind(to_everyone)
    .fetch_one(&mut *connection)
    .await?;
    if !is_change && count >= MAX_SHARES_PER_RESOURCE {
        return Err(Error::Limit("too many shares".into()));
    }
    Ok(())
}

pub(super) struct NewShare<'a> {
    pub tenant: &'a str,
    pub resource: &'a Resource,
    pub grantee: Grantee,
    pub actions: &'a [String],
    pub user: Option<i64>,
}

impl NewShare<'_> {
    pub(super) async fn write(&self, connection: &mut PgConnection) -> Result<ResourceShare> {
        require_room(connection, self.tenant, self.resource, self.grantee).await?;
        let id = self.upsert(connection).await?;
        let app = (self.tenant, self.resource.owner.as_str());
        met(connection, app, self.grantee).await?;
        Ok(ResourceShare {
            id,
            grantee: self.grantee,
            actions: self.actions.to_vec(),
        })
    }

    pub(super) async fn upsert(
        &self,
        connection: &mut PgConnection,
    ) -> std::result::Result<i64, sqlx::Error> {
        let (to_user, to_group, to_everyone) = self.grantee.columns();
        sqlx::query_scalar(
            "INSERT INTO plugin_resource_shares
             (tenant, plugin_id, kind, resource_id, user_id, group_id, actions, created_by,
              created_at, everyone)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             ON CONFLICT (tenant, plugin_id, kind, resource_id, user_id, group_id)
             DO UPDATE SET actions = excluded.actions RETURNING id",
        )
        .bind(self.tenant)
        .bind(&self.resource.owner)
        .bind(&self.resource.kind)
        .bind(&self.resource.id)
        .bind(to_user)
        .bind(to_group)
        .bind(self.actions)
        .bind(self.user)
        .bind(unix_now())
        .bind(to_everyone)
        .fetch_one(connection)
        .await
    }
}
