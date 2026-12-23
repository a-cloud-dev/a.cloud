use serde_json::json;
use sqlx::{PgConnection, Postgres, Transaction};

use super::delegation::has_manager;
use super::members::NewShare;
use super::{Grantee, Resource, SHARE_ACTION};
use crate::capabilities::audit::record;
use crate::iam::{Iam, Principal, Resource as IamResource, catalogue};
use crate::{Error, Result};

const LOCK: &str = "SELECT tenant, plugin_id, kind, resource_id, shared
    FROM plugin_resources WHERE number = $1 FOR UPDATE";

const IS_HELD: &str = "SELECT EXISTS (
    SELECT 1 FROM plugin_resource_shares s
    WHERE s.tenant = $1 AND s.plugin_id = $2 AND s.kind = $3 AND s.resource_id = $4
      AND $5 = ANY(s.actions)
      AND (s.everyone OR EXISTS (SELECT 1 FROM users u WHERE u.id = s.user_id AND u.deleted_at IS NULL)
           OR EXISTS (SELECT 1 FROM group_members m JOIN users u ON u.id = m.user_id
                      WHERE m.group_id = s.group_id AND u.deleted_at IS NULL)))";

const IS_SELF: &str = "SELECT coalesce($2 = $1, false)
    OR EXISTS (SELECT 1 FROM group_members WHERE group_id = $3 AND user_id = $1)";

struct Unmanaged {
    tenant: String,
    resource: Resource,
}

fn refused(reason: &str) -> Error {
    Error::invalid("manager", reason)
}

async fn lock_unmanaged(connection: &mut PgConnection, number: i64) -> Result<Unmanaged> {
    let found: Option<(String, String, String, String, bool)> = sqlx::query_as(LOCK)
        .bind(number)
        .fetch_optional(&mut *connection)
        .await?;
    let (tenant, owner, kind, id, is_shared) = found.ok_or(Error::NotFound)?;
    let is_held: bool = sqlx::query_scalar(IS_HELD)
        .bind(&tenant)
        .bind(&owner)
        .bind(&kind)
        .bind(&id)
        .bind(SHARE_ACTION)
        .fetch_one(connection)
        .await?;
    if !is_shared || is_held {
        return Err(refused(
            "only a shared resource that nobody can manage gets a new manager",
        ));
    }
    let resource = Resource { owner, kind, id };
    Ok(Unmanaged { tenant, resource })
}

async fn require_somebody_else(
    connection: &mut PgConnection,
    actor: i64,
    grantee: Grantee,
) -> Result<()> {
    let (user, group, _) = grantee.columns();
    let is_self: bool = sqlx::query_scalar(IS_SELF)
        .bind(actor)
        .bind(user)
        .bind(group)
        .fetch_one(connection)
        .await?;
    if is_self {
        Err(refused("name somebody else, not yourself or your group"))
    } else {
        Ok(())
    }
}

async fn appoint(
    mut tx: Transaction<'_, Postgres>,
    found: &Unmanaged,
    share: NewShare<'_>,
) -> Result<()> {
    share
        .upsert(&mut tx)
        .await
        .map_err(|error| match error.as_database_error() {
            Some(failure) if failure.is_foreign_key_violation() => {
                refused("the user or group does not exist")
            }
            _ => Error::from(error),
        })?;
    if !has_manager(&mut tx, &found.tenant, &found.resource).await? {
        return Err(refused("name an active account or a group with one"));
    }
    let (user, group, _) = share.grantee.columns();
    let details = json!({"tenant": found.tenant, "kind": found.resource.kind,
        "id": found.resource.id, "user": user, "group": group});
    record(
        &mut tx,
        Some(share.user),
        "iam.plugin_resource.manager",
        &found.resource.owner,
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

impl Iam {
    pub async fn name_plugin_manager(
        &self,
        actor: i64,
        number: i64,
        manager: Principal,
    ) -> Result<()> {
        self.require(actor, catalogue::MANAGE, IamResource::SYSTEM)
            .await?;
        let grantee = match manager {
            Principal::User(id) => Grantee::User(id),
            Principal::Group(id) => Grantee::Group(id),
        };
        let kinds = self.plugin_kinds().await?;
        let mut tx = self.db.begin().await?;
        let found = lock_unmanaged(&mut tx, number).await?;
        require_somebody_else(&mut tx, actor, grantee).await?;
        let actions = kinds
            .into_iter()
            .find(|known| known.plugin == found.resource.owner && known.kind == found.resource.kind)
            .map(|known| known.actions)
            .ok_or_else(|| refused("the plugin of this resource is not active"))?;
        let share = NewShare {
            tenant: &found.tenant,
            resource: &found.resource,
            grantee,
            actions: &actions,
            user: actor,
        };
        appoint(tx, &found, share).await
    }
}
