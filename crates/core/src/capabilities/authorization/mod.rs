mod declared;
mod delegation;
mod guards;
mod held_rooms;
mod listing;
mod managed;
mod members;
mod others;
mod ownership;
mod people;
mod recovery;
mod rooms;
mod standing;
mod visible;

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};

use self::delegation::{Change, require_manager_left, require_may_change};
use self::members::NewShare;
use self::standing::Standing;
use super::audit::record;
use super::{CapabilityError, CapabilityResult, Invocation};
use crate::capabilities::identity::require_user;

pub use guards::{RoomGuard, RoomRight};
pub use held_rooms::{HeldRoom, HeldStream, RoomStanding, StreamStanding};
pub use listing::{Accessible, AccessiblePage, MAX_PAGE};
pub use others::{LiveSubject, Watcher};
pub use people::{MAX_PEOPLE, PeopleAsked, PeoplePage, PersonActions};
pub use rooms::RoomRights;
pub use visible::{Audience, Declarations, Entry, entries_seen};

pub const SHARE_ACTION: &str = "share";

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
    Everyone,
}

impl Grantee {
    fn from_columns(user: Option<i64>, group: Option<i64>, everyone: bool) -> Option<Self> {
        match (user, group, everyone) {
            (Some(user), None, false) => Some(Self::User(user)),
            (None, Some(group), false) => Some(Self::Group(group)),
            (None, None, true) => Some(Self::Everyone),
            _ => None,
        }
    }

    fn columns(self) -> (Option<i64>, Option<i64>, bool) {
        match self {
            Self::User(id) => (Some(id), None, false),
            Self::Group(id) => (None, Some(id), false),
            Self::Everyone => (None, None, true),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub grantee: Grantee,
    pub actions: Vec<String>,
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
    everyone: bool,
    actions: Vec<String>,
}

impl ShareRow {
    fn share(self) -> Option<ResourceShare> {
        Some(ResourceShare {
            id: self.id,
            grantee: Grantee::from_columns(self.user_id, self.group_id, self.everyone)?,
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

#[derive(Clone)]
pub struct Resources {
    db: PgPool,
}

impl Resources {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn check(
        &self,
        invocation: &Invocation,
        resource: &Resource,
        action: &str,
    ) -> CapabilityResult<bool> {
        check_reference(&resource.kind, &resource.id)?;
        let user = require_user(&mut *self.db.acquire().await?, invocation).await?;
        let standing = self.standing(invocation, resource, user).await?;
        let mut connection = self.db.acquire().await?;
        Ok(standing.held(&mut connection, user).await?.may(action))
    }

    pub async fn my_actions(
        &self,
        invocation: &Invocation,
        resource: &Resource,
    ) -> CapabilityResult<Vec<String>> {
        check_reference(&resource.kind, &resource.id)?;
        let user = require_user(&mut *self.db.acquire().await?, invocation).await?;
        let declared = self
            .declared_by(invocation, &resource.owner, &resource.kind)
            .await?;
        let standing = self.standing(invocation, resource, user).await?;
        let mut connection = self.db.acquire().await?;
        let held = standing.held(&mut connection, user).await?;
        Ok(declared
            .actions()
            .iter()
            .filter(|action| held.may(action))
            .cloned()
            .collect())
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
        let user = require_user(&mut *self.db.acquire().await?, invocation).await?;
        self.declared(invocation, kind)
            .await?
            .require(kind, actions)?;
        let resource = owned(invocation, kind, id);
        let standing = self.standing(invocation, &resource, user).await?;
        let mut tx = self.db.begin().await?;
        let change = Change {
            user,
            grantee,
            wanted: actions,
        };
        let shared = require_may_change(&mut tx, &standing, &change).await?;
        let new = NewShare {
            tenant: &invocation.tenant,
            resource: &resource,
            grantee,
            actions,
            user,
        };
        let share = new.write(&mut tx).await?;
        if shared {
            require_manager_left(&mut tx, invocation, &resource).await?;
        }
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
        let user = require_user(&mut *self.db.acquire().await?, invocation).await?;
        let resource = owned(invocation, kind, id);
        let standing = self.standing(invocation, &resource, user).await?;
        let mut connection = self.db.acquire().await?;
        if !standing.held(&mut connection, user).await?.may_manage() {
            return Err(CapabilityError::Denied);
        }
        let rows: Vec<ShareRow> = sqlx::query_as(
            "SELECT id, user_id, group_id, everyone, actions FROM plugin_resource_shares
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
        let user = require_user(&mut *self.db.acquire().await?, invocation).await?;
        let mut connection = self.db.acquire().await?;
        let (resource, grantee) = find_share(&mut connection, invocation, share).await?;
        drop(connection);
        let standing = self.standing(invocation, &resource, user).await?;
        let mut tx = self.db.begin().await?;
        let change = Change {
            user,
            grantee,
            wanted: &[],
        };
        let shared = require_may_change(&mut tx, &standing, &change).await?;
        sqlx::query("DELETE FROM plugin_resource_shares WHERE id = $1")
            .bind(share)
            .execute(&mut *tx)
            .await?;
        if shared {
            require_manager_left(&mut tx, invocation, &resource).await?;
        }
        let details = json!({"kind": resource.kind, "id": resource.id, "share": share});
        audited(tx, invocation, user, "component.unshare", details).await?;
        Ok(())
    }
}

#[derive(sqlx::FromRow)]
struct FoundShare {
    kind: String,
    resource_id: String,
    user_id: Option<i64>,
    group_id: Option<i64>,
    everyone: bool,
}

async fn find_share(
    connection: &mut PgConnection,
    invocation: &Invocation,
    share: i64,
) -> CapabilityResult<(Resource, Grantee)> {
    let found: Option<FoundShare> = sqlx::query_as(
        "SELECT kind, resource_id, user_id, group_id, everyone FROM plugin_resource_shares
         WHERE id = $1 AND tenant = $2 AND plugin_id = $3",
    )
    .bind(share)
    .bind(&invocation.tenant)
    .bind(&invocation.plugin)
    .fetch_optional(connection)
    .await?;
    let found = found.ok_or(CapabilityError::Denied)?;
    let grantee = Grantee::from_columns(found.user_id, found.group_id, found.everyone)
        .ok_or(CapabilityError::Denied)?;
    Ok((owned(invocation, &found.kind, &found.resource_id), grantee))
}

async fn lock_resource(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
) -> CapabilityResult<bool> {
    let shared: Option<bool> = sqlx::query_scalar(
        "SELECT shared FROM plugin_resources
         WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4 FOR UPDATE",
    )
    .bind(tenant)
    .bind(&resource.owner)
    .bind(&resource.kind)
    .bind(&resource.id)
    .fetch_optional(connection)
    .await?;
    shared.ok_or(CapabilityError::Denied)
}

fn unavailable(error: crate::Error) -> CapabilityError {
    tracing::error!(%error, "the access rules could not be read");
    CapabilityError::Unavailable
}

pub const FORGET: &str = "DELETE FROM plugin_resources WHERE plugin_id = $1";

pub async fn forget(c: &mut PgConnection, app: &str) -> crate::Result<()> {
    sqlx::query(FORGET).bind(app).execute(c).await?;
    Ok(())
}
