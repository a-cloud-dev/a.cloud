use super::Resources;
use serde_json::json;
use sqlx::{PgConnection, Postgres, Transaction};

use super::delegation::require_manager_left;
use super::members::{MAX_SHARES_PER_RESOURCE, NewShare};
use super::{
    Grantee, Member, Resource, audited, check_reference, lock_resource, owned, require_named,
};
use crate::identity::{Naming, met};
use crate::{Call, Error, Result};
use acloud_base::secret::unix_now;

const UNKNOWN_OWNER: &str = "unknown new owner";

pub(super) async fn insert_resource(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    owner: Option<i64>,
) -> Result<()> {
    let added = sqlx::query(
        "INSERT INTO plugin_resources
         (tenant, plugin_id, kind, resource_id, owner_id, shared, created_at)
         VALUES ($1, $2, $3, $4, $5, $5 IS NULL, $6)
         ON CONFLICT (tenant, plugin_id, kind, resource_id) DO NOTHING",
    )
    .bind(tenant)
    .bind(&resource.owner)
    .bind(&resource.kind)
    .bind(&resource.id)
    .bind(owner)
    .bind(unix_now())
    .execute(connection)
    .await?;
    if added.rows_affected() == 0 {
        return Err(Error::Conflict("the resource is already registered".into()));
    }
    Ok(())
}

impl Resources {
    pub async fn register(&self, invocation: &Call, kind: &str, id: &str) -> Result<()> {
        check_reference(kind, id)?;
        let user = self.rights.person(invocation).await?;
        self.declared(invocation, kind).await?;
        let resource = owned(invocation, kind, id);
        let mut tx = self.db.begin().await?;
        insert_resource(&mut tx, &invocation.tenant, &resource, Some(user)).await?;
        let details = json!({"kind": kind, "id": id});
        audited(tx, invocation, user, "component.register", details).await
    }

    pub async fn register_shared(
        &self,
        invocation: &Call,
        kind: &str,
        id: &str,
        members: &[Member],
    ) -> Result<()> {
        check_reference(kind, id)?;
        let user = self.rights.person(invocation).await?;
        let declared = self.declared(invocation, kind).await?;
        let limit = usize::try_from(MAX_SHARES_PER_RESOURCE).unwrap_or(usize::MAX);
        if members.len() > limit {
            return Err(Error::Limit("too many shares".into()));
        }
        for member in members {
            declared.require(kind, &member.actions)?;
        }
        let resource = owned(invocation, kind, id);
        let naming = Naming::of(&self.rights, invocation, user).await?;
        let mut tx = self.db.begin().await?;
        for member in members {
            require_named(&mut tx, (naming, invocation), member.grantee).await?;
        }
        insert_resource(&mut tx, &invocation.tenant, &resource, None).await?;
        add_members(&mut tx, invocation, &resource, members, user).await?;
        require_manager_left(&mut tx, invocation, &resource).await?;
        let details = json!({"kind": kind, "id": id, "members": members.len()});
        audited(tx, invocation, user, "component.register", details).await
    }

    pub async fn transfer(
        &self,
        invocation: &Call,
        kind: &str,
        id: &str,
        new_owner: i64,
    ) -> Result<()> {
        check_reference(kind, id)?;
        let user = self.rights.person(invocation).await?;
        let resource = owned(invocation, kind, id);
        let standing = self.standing(invocation, &resource, user).await?;
        let naming = Naming::of(&self.rights, invocation, user).await?;
        let mut tx = self.db.begin().await?;
        lock_resource(&mut tx, &invocation.tenant, &resource).await?;
        let held = standing.held(&mut tx, user).await?;
        if !(held.is_owner() && held.may_manage()) {
            return Err(Error::Denied);
        }
        let grantee = Grantee::User(new_owner);
        if !naming.knows(&mut tx, invocation, grantee).await? {
            return Err(Error::Invalid(UNKNOWN_OWNER.into()));
        }
        move_owner(&mut tx, &invocation.tenant, &resource, new_owner).await?;
        let app = (invocation.tenant.as_str(), invocation.plugin.as_str());
        met(&mut tx, app, grantee).await?;
        let details = json!({"kind": kind, "id": id, "owner": new_owner});
        audited(tx, invocation, user, "component.transfer", details).await
    }

    pub async fn unregister(&self, invocation: &Call, kind: &str, id: &str) -> Result<()> {
        check_reference(kind, id)?;
        let user = self.rights.person(invocation).await?;
        let resource = owned(invocation, kind, id);
        let standing = self.standing(invocation, &resource, user).await?;
        let mut tx = self.db.begin().await?;
        let shared = lock_resource(&mut tx, &invocation.tenant, &resource).await?;
        let shared_out = shared_actions(&mut tx, &invocation.tenant, &resource).await?;
        let held = standing.held(&mut tx, user).await?;
        if !((shared || held.is_owner()) && held.may_manage() && held.may_all(&shared_out)) {
            return Err(Error::Denied);
        }
        remove(tx, invocation, &resource, user).await
    }
}

async fn add_members(
    connection: &mut PgConnection,
    invocation: &Call,
    resource: &Resource,
    members: &[Member],
    user: i64,
) -> Result<()> {
    for member in members {
        let share = NewShare {
            tenant: &invocation.tenant,
            resource,
            grantee: member.grantee,
            actions: &member.actions,
            user: Some(user),
        };
        share.write(connection).await?;
    }
    Ok(())
}

pub(super) async fn move_owner(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    new_owner: i64,
) -> Result<()> {
    let moved = sqlx::query(
        "UPDATE plugin_resources SET owner_id = $5
         WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
           AND EXISTS (SELECT 1 FROM users WHERE id = $5 AND NOT is_disabled)",
    )
    .bind(tenant)
    .bind(&resource.owner)
    .bind(&resource.kind)
    .bind(&resource.id)
    .bind(new_owner)
    .execute(connection)
    .await?;
    if moved.rows_affected() == 0 {
        return Err(Error::Invalid(UNKNOWN_OWNER.into()));
    }
    Ok(())
}

async fn shared_actions(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
) -> std::result::Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT unnest(actions) FROM plugin_resource_shares
         WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4",
    )
    .bind(tenant)
    .bind(&resource.owner)
    .bind(&resource.kind)
    .bind(&resource.id)
    .fetch_all(connection)
    .await
}

pub(super) async fn delete(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
) -> Result<()> {
    sqlx::query(
        "DELETE FROM plugin_resources
         WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4",
    )
    .bind(tenant)
    .bind(&resource.owner)
    .bind(&resource.kind)
    .bind(&resource.id)
    .execute(connection)
    .await?;
    Ok(())
}

async fn remove(
    mut tx: Transaction<'_, Postgres>,
    invocation: &Call,
    resource: &Resource,
    user: i64,
) -> Result<()> {
    delete(&mut tx, &invocation.tenant, resource).await?;
    let details = json!({"kind": resource.kind, "id": resource.id});
    audited(tx, invocation, user, "component.unregister", details).await
}
