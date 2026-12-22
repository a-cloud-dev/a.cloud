mod delegation;
mod ownership;

use serde_json::{Value, json};
use sqlx::{PgConnection, Postgres, Transaction};

use self::delegation::{Change, require_may_change};
use super::audit::record;
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::secret::unix_now;

pub const SHARE_ACTION: &str = "share";
const MAX_ACTIONS: usize = 16;
const MAX_SHARES_PER_RESOURCE: i64 = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub owner: String,
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grantee {
    User(i64),
    Group(i64),
}

impl Grantee {
    fn from_columns(user: Option<i64>, group: Option<i64>) -> Option<Self> {
        match (user, group) {
            (Some(user), None) => Some(Self::User(user)),
            (None, Some(group)) => Some(Self::Group(group)),
            _ => None,
        }
    }

    fn columns(self) -> (Option<i64>, Option<i64>) {
        match self {
            Self::User(id) => (Some(id), None),
            Self::Group(id) => (None, Some(id)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceShare {
    pub id: i64,
    pub grantee: Grantee,
    pub actions: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct ShareRow {
    id: i64,
    user_id: Option<i64>,
    group_id: Option<i64>,
    actions: Vec<String>,
}

impl ShareRow {
    fn share(self) -> Option<ResourceShare> {
        Some(ResourceShare {
            id: self.id,
            grantee: Grantee::from_columns(self.user_id, self.group_id)?,
            actions: self.actions,
        })
    }
}

fn is_name(text: &str, extra: &[u8]) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || extra.contains(&b))
}

fn check_reference(kind: &str, id: &str) -> CapabilityResult<()> {
    if !is_name(kind, b"._-") || !(1..=200).contains(&id.len()) || id.contains('\0') {
        return Err(CapabilityError::Invalid(
            "a resource needs a kind of a-z 0-9 . _ - and an id of 1 to 200 bytes".into(),
        ));
    }
    Ok(())
}

const HOLDS: &str = "SELECT EXISTS (
    SELECT 1 FROM plugin_resources
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4 AND owner_id = $6)
OR EXISTS (
    SELECT 1 FROM plugin_resource_shares
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
      AND $5 = ANY(actions)
      AND (user_id = $6
           OR group_id IN (SELECT group_id FROM group_members WHERE user_id = $6)))";

async fn holds(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    action: &str,
    user: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(HOLDS)
        .bind(tenant)
        .bind(&resource.owner)
        .bind(&resource.kind)
        .bind(&resource.id)
        .bind(action)
        .bind(user)
        .fetch_one(connection)
        .await
}

fn owned(invocation: &Invocation, kind: &str, id: &str) -> Resource {
    Resource {
        owner: invocation.plugin.clone(),
        kind: kind.to_owned(),
        id: id.to_owned(),
    }
}

async fn audited(
    mut tx: Transaction<'_, Postgres>,
    invocation: &Invocation,
    user: i64,
    action: &str,
    details: Value,
) -> CapabilityResult<()> {
    record(&mut tx, Some(user), action, &invocation.plugin, details).await?;
    tx.commit().await?;
    Ok(())
}

impl Capabilities {
    pub async fn check(
        &self,
        invocation: &Invocation,
        resource: &Resource,
        action: &str,
    ) -> CapabilityResult<bool> {
        check_reference(&resource.kind, &resource.id)?;
        let user = self.require_user(invocation).await?;
        let mut connection = self.db.acquire().await?;
        Ok(holds(&mut connection, &invocation.tenant, resource, action, user).await?)
    }

    pub async fn share(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
        grantee: Grantee,
        actions: &[String],
    ) -> CapabilityResult<ResourceShare> {
        check_reference(kind, id)?;
        if actions.is_empty()
            || actions.len() > MAX_ACTIONS
            || !actions.iter().all(|action| is_name(action, b"._-"))
        {
            return Err(CapabilityError::Invalid("1 to 16 action names".into()));
        }
        let user = self.require_user(invocation).await?;
        let resource = owned(invocation, kind, id);
        let mut tx = self.db.begin().await?;
        let change = Change {
            user,
            grantee,
            wanted: actions,
        };
        require_may_change(&mut tx, &invocation.tenant, &resource, &change).await?;
        let share = insert(&mut tx, invocation, &resource, grantee, actions, user).await?;
        let details = json!({"kind": kind, "id": id, "share": share.id, "actions": actions});
        audited(tx, invocation, user, "component.share", details).await?;
        Ok(share)
    }

    pub async fn shares(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
    ) -> CapabilityResult<Vec<ResourceShare>> {
        check_reference(kind, id)?;
        let user = self.require_user(invocation).await?;
        let resource = owned(invocation, kind, id);
        let mut connection = self.db.acquire().await?;
        require_manager(&mut connection, &invocation.tenant, &resource, user).await?;
        let rows: Vec<ShareRow> = sqlx::query_as(
            "SELECT id, user_id, group_id, actions FROM plugin_resource_shares
             WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
             ORDER BY id",
        )
        .bind(&invocation.tenant)
        .bind(&resource.owner)
        .bind(kind)
        .bind(id)
        .fetch_all(&mut *connection)
        .await?;
        Ok(rows.into_iter().filter_map(ShareRow::share).collect())
    }

    pub async fn revoke_share(&self, invocation: &Invocation, share: i64) -> CapabilityResult<()> {
        let user = self.require_user(invocation).await?;
        let mut tx = self.db.begin().await?;
        let (resource, grantee) = find_share(&mut tx, invocation, share).await?;
        let change = Change {
            user,
            grantee,
            wanted: &[],
        };
        require_may_change(&mut tx, &invocation.tenant, &resource, &change).await?;
        sqlx::query("DELETE FROM plugin_resource_shares WHERE id = $1")
            .bind(share)
            .execute(&mut *tx)
            .await?;
        let details = json!({"kind": resource.kind, "id": resource.id, "share": share});
        audited(tx, invocation, user, "component.unshare", details).await?;
        Ok(())
    }
}

async fn find_share(
    connection: &mut PgConnection,
    invocation: &Invocation,
    share: i64,
) -> CapabilityResult<(Resource, Grantee)> {
    let found: Option<(String, String, Option<i64>, Option<i64>)> = sqlx::query_as(
        "SELECT kind, resource_id, user_id, group_id FROM plugin_resource_shares
         WHERE id = $1 AND tenant = $2 AND plugin_id = $3",
    )
    .bind(share)
    .bind(&invocation.tenant)
    .bind(&invocation.plugin)
    .fetch_optional(connection)
    .await?;
    let (kind, id, user, group) = found.ok_or(CapabilityError::Denied)?;
    let grantee = Grantee::from_columns(user, group).ok_or(CapabilityError::Denied)?;
    Ok((owned(invocation, &kind, &id), grantee))
}

async fn lock_resource(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
) -> CapabilityResult<Option<i64>> {
    let owner: Option<Option<i64>> = sqlx::query_scalar(
        "SELECT owner_id FROM plugin_resources
         WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4 FOR UPDATE",
    )
    .bind(tenant)
    .bind(&resource.owner)
    .bind(&resource.kind)
    .bind(&resource.id)
    .fetch_optional(connection)
    .await?;
    owner.ok_or(CapabilityError::Denied)
}

async fn require_owner(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    user: i64,
) -> CapabilityResult<()> {
    if lock_resource(connection, tenant, resource).await? == Some(user) {
        Ok(())
    } else {
        Err(CapabilityError::Denied)
    }
}

async fn require_manager(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    user: i64,
) -> CapabilityResult<()> {
    if holds(connection, tenant, resource, SHARE_ACTION, user).await? {
        Ok(())
    } else {
        Err(CapabilityError::Denied)
    }
}

async fn require_room(
    connection: &mut PgConnection,
    invocation: &Invocation,
    resource: &Resource,
    grantee: Grantee,
) -> CapabilityResult<()> {
    let (to_user, to_group) = grantee.columns();
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND NOT is_disabled)
             OR EXISTS (SELECT 1 FROM groups WHERE id = $2)",
    )
    .bind(to_user)
    .bind(to_group)
    .fetch_one(&mut *connection)
    .await?;
    if !exists {
        return Err(CapabilityError::Invalid("unknown grantee".into()));
    }
    let (count, is_change): (i64, bool) = sqlx::query_as(
        "SELECT count(*), coalesce(bool_or(user_id IS NOT DISTINCT FROM $5
                                       AND group_id IS NOT DISTINCT FROM $6), false)
         FROM plugin_resource_shares
         WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4",
    )
    .bind(&invocation.tenant)
    .bind(&resource.owner)
    .bind(&resource.kind)
    .bind(&resource.id)
    .bind(to_user)
    .bind(to_group)
    .fetch_one(&mut *connection)
    .await?;
    if !is_change && count >= MAX_SHARES_PER_RESOURCE {
        return Err(CapabilityError::Limit("too many shares".into()));
    }
    Ok(())
}

async fn insert(
    connection: &mut PgConnection,
    invocation: &Invocation,
    resource: &Resource,
    grantee: Grantee,
    actions: &[String],
    user: i64,
) -> CapabilityResult<ResourceShare> {
    let (to_user, to_group) = grantee.columns();
    require_room(connection, invocation, resource, grantee).await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO plugin_resource_shares
         (tenant, plugin_id, kind, resource_id, user_id, group_id, actions, created_by, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (tenant, plugin_id, kind, resource_id, user_id, group_id)
         DO UPDATE SET actions = excluded.actions RETURNING id",
    )
    .bind(&invocation.tenant)
    .bind(&resource.owner)
    .bind(&resource.kind)
    .bind(&resource.id)
    .bind(to_user)
    .bind(to_group)
    .bind(actions)
    .bind(user)
    .bind(unix_now())
    .fetch_one(connection)
    .await?;
    Ok(ResourceShare {
        id,
        grantee,
        actions: actions.to_vec(),
    })
}
