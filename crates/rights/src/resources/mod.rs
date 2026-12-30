mod decisions;
mod declared;
mod delegation;
mod guards;
mod held;
mod kept;
mod left;
mod listing;
mod managed;
mod members;
mod others;
mod ownership;
mod people;
mod recovery;
mod standing;
mod unmanaged;
mod visible;

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};

use self::delegation::{Change, require_manager_left, require_may_change};
use self::members::NewShare;
use self::standing::Standing;
use crate::audit::record;
use crate::identity::Naming;
use crate::{Call, Error, Result, Rights};

pub use decisions::lock_answers;
pub use guards::{RoomGuard, RoomKey, RoomRight, guards_of};
pub use held::HeldFor;
pub use kept::LEFT_PER_APP;
pub use kept::{Decision, Ended, Kept, Leaves, end, leave_later, new_owner};
pub use left::{Left, Settled, Thing, ThingPage, settle};
pub use listing::{Accessible, AccessiblePage, MAX_PAGE};
pub use others::{Claim, LiveSubject, Person, Watcher, people_claiming};
pub use people::{MAX_PEOPLE, PeopleAsked, PeoplePage, PersonActions};
pub use unmanaged::Unmanaged;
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

async fn require_named(
    connection: &mut PgConnection,
    (naming, by): (Naming, &Call),
    grantee: Grantee,
) -> Result<()> {
    if naming.knows(connection, by, grantee).await? {
        return Ok(());
    }
    Err(Error::Invalid(members::UNKNOWN_GRANTEE.into()))
}

fn is_name(text: &str, extra: &[u8]) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || extra.contains(&b))
}

fn check_reference(kind: &str, id: &str) -> Result<()> {
    if !is_name(kind, b"._-") || !(1..=200).contains(&id.len()) || id.contains('\0') {
        return Err(Error::Invalid(
            "a resource needs a kind of a-z 0-9 . _ - and an id of 1 to 200 bytes".into(),
        ));
    }
    Ok(())
}

fn owned(invocation: &Call, kind: &str, id: &str) -> Resource {
    Resource {
        owner: invocation.plugin.clone(),
        kind: kind.to_owned(),
        id: id.to_owned(),
    }
}

async fn audited(
    mut tx: Transaction<'_, Postgres>,
    invocation: &Call,
    user: i64,
    action: &str,
    details: Value,
) -> Result<()> {
    record(&mut tx, Some(user), action, &invocation.plugin, details).await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Clone)]
pub struct Resources {
    db: PgPool,
    rights: Rights,
}

impl Resources {
    #[must_use]
    pub fn new(rights: Rights) -> Self {
        Self {
            db: rights.db().clone(),
            rights,
        }
    }

    pub const fn db(&self) -> &PgPool {
        &self.db
    }

    pub async fn check(
        &self,
        invocation: &Call,
        resource: &Resource,
        action: &str,
    ) -> Result<bool> {
        check_reference(&resource.kind, &resource.id)?;
        let user = self.rights.person(invocation).await?;
        let standing = self.standing(invocation, resource, user).await?;
        let mut connection = self.db.acquire().await?;
        Ok(standing.held(&mut connection, user).await?.may(action))
    }

    pub async fn my_actions(&self, invocation: &Call, resource: &Resource) -> Result<Vec<String>> {
        check_reference(&resource.kind, &resource.id)?;
        let user = self.rights.person(invocation).await?;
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
        invocation: &Call,
        kind: &str,
        id: &str,
        grantee: Grantee,
        actions: &[String],
    ) -> Result<ResourceShare> {
        check_reference(kind, id)?;
        let user = self.rights.person(invocation).await?;
        self.declared(invocation, kind)
            .await?
            .require(kind, actions)?;
        let resource = owned(invocation, kind, id);
        let standing = self.standing(invocation, &resource, user).await?;
        let naming = Naming::of(&self.rights, invocation, user).await?;
        let mut tx = self.db.begin().await?;
        let change = Change {
            user,
            grantee,
            wanted: actions,
        };
        let shared = require_may_change(&mut tx, &standing, &change).await?;
        require_named(&mut tx, (naming, invocation), grantee).await?;
        let new = NewShare {
            tenant: &invocation.tenant,
            resource: &resource,
            grantee,
            actions,
            user: Some(user),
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
        invocation: &Call,
        kind: &str,
        id: &str,
    ) -> Result<Vec<ResourceShare>> {
        check_reference(kind, id)?;
        let user = self.rights.person(invocation).await?;
        let resource = owned(invocation, kind, id);
        let standing = self.standing(invocation, &resource, user).await?;
        let mut connection = self.db.acquire().await?;
        if !standing.held(&mut connection, user).await?.may_manage() {
            return Err(Error::Denied);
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

    pub async fn revoke_share(&self, invocation: &Call, share: i64) -> Result<()> {
        let user = self.rights.person(invocation).await?;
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
    invocation: &Call,
    share: i64,
) -> Result<(Resource, Grantee)> {
    let found: Option<FoundShare> = sqlx::query_as(
        "SELECT kind, resource_id, user_id, group_id, everyone FROM plugin_resource_shares
         WHERE id = $1 AND tenant = $2 AND plugin_id = $3",
    )
    .bind(share)
    .bind(&invocation.tenant)
    .bind(&invocation.plugin)
    .fetch_optional(connection)
    .await?;
    let found = found.ok_or(Error::Denied)?;
    let grantee = Grantee::from_columns(found.user_id, found.group_id, found.everyone)
        .ok_or(Error::Denied)?;
    Ok((owned(invocation, &found.kind, &found.resource_id), grantee))
}

async fn lock_resource(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
) -> Result<bool> {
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
    shared.ok_or(Error::Denied)
}

pub fn unavailable(error: acloud_base::Error) -> Error {
    tracing::error!(%error, "the access rules could not be read");
    Error::Unavailable
}

pub const FORGET: &str = "DELETE FROM plugin_resources WHERE plugin_id = $1";
