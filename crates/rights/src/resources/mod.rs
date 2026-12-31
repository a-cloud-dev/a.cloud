mod change;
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
mod pending;
mod people;
mod recovery;
mod sharing;
mod standing;
mod still;
mod thing;
mod unmanaged;
mod view;
mod visible;

use serde_json::Value;
use sqlx::{PgConnection, PgPool};

use crate::audit::record;
use crate::identity::Naming;
use crate::{Call, Error, Result, Rights};

use self::sharing::ShareRow;
use self::standing::Standing;
pub use crate::identity::Naming as Asker;
pub use change::{Change, Claim as ClaimedEvent, Gone, Shared, Touched, Write};
pub use decisions::lock_answers;
pub use guards::{RoomGuard, RoomKey, RoomRight, guards_of};
pub use held::HeldFor;
pub use kept::LEFT_PER_APP;
pub use kept::{Decision, Ended, Kept, Leaves, end, leave_later, new_owner};
pub use left::{Left, Settled, settle};
pub use listing::{Accessible, AccessiblePage, MAX_PAGE};
pub use others::{Claim, LiveSubject, Person, Watcher, people_claiming};
pub use pending::sweep_kept;
pub use people::{MAX_PEOPLE, PeopleAsked, PeoplePage, PersonActions};
pub use thing::{Thing, ThingPage};
pub use unmanaged::Unmanaged;
pub use view::{About, Reading};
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

#[derive(Debug)]
pub struct Noted {
    user: Option<i64>,
    action: &'static str,
    details: Value,
}

pub async fn noted(connection: &mut PgConnection, invocation: &Call, what: Noted) -> Result<()> {
    record(
        connection,
        what.user,
        what.action,
        &invocation.plugin,
        what.details,
    )
    .await?;
    Ok(())
}

#[derive(Clone)]
pub struct Resources {
    db: PgPool,
    rights: Rights,
    pending: Option<std::sync::Arc<Change>>,
}

impl Resources {
    #[must_use]
    pub fn new(rights: Rights) -> Self {
        Self {
            db: rights.db().clone(),
            rights,
            pending: None,
        }
    }

    pub const fn db(&self) -> &PgPool {
        &self.db
    }

    pub async fn asker(&self, invocation: &Call) -> Result<Asker> {
        let user = self.rights.person(invocation).await?;
        Naming::of(&self.rights, invocation, user).await
    }

    pub async fn check(
        &self,
        invocation: &Call,
        resource: &Resource,
        action: &str,
    ) -> Result<bool> {
        let user = self.rights.person(invocation).await?;
        let about = About::One {
            owner: &resource.owner,
            kind: &resource.kind,
            id: &resource.id,
        };
        let mut connection = self.reading(invocation, about).await?;
        self.check_on(&mut connection, invocation, user, (resource, action))
            .await
    }

    pub async fn check_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        user: i64,
        (resource, action): (&Resource, &str),
    ) -> Result<bool> {
        check_reference(&resource.kind, &resource.id)?;
        let standing = self
            .standing(connection, invocation, resource, user)
            .await?;
        Ok(standing.held(connection, user).await?.may(action))
    }

    pub async fn my_actions(&self, invocation: &Call, resource: &Resource) -> Result<Vec<String>> {
        let user = self.rights.person(invocation).await?;
        let about = About::One {
            owner: &resource.owner,
            kind: &resource.kind,
            id: &resource.id,
        };
        let mut connection = self.reading(invocation, about).await?;
        self.my_actions_on(&mut connection, invocation, user, resource)
            .await
    }

    pub async fn my_actions_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        user: i64,
        resource: &Resource,
    ) -> Result<Vec<String>> {
        check_reference(&resource.kind, &resource.id)?;
        let declared = self
            .declared_by(connection, invocation, &resource.owner, &resource.kind)
            .await?;
        let standing = self
            .standing(connection, invocation, resource, user)
            .await?;
        let held = standing.held(connection, user).await?;
        Ok(declared
            .actions()
            .iter()
            .filter(|action| held.may(action))
            .cloned()
            .collect())
    }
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
