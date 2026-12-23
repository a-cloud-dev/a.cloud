mod additions;
mod alarms;
mod changes;
mod content;
mod manage;
mod read;
mod ringing;
mod schedule;
mod write;

use sqlx::PgPool;

use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::calendar::{Calendars, Visibility, mask_text, visibility};
use crate::collections::{Collection, Collections, Grants, Kind, Object, Role};
use crate::iam::Iam;
use crate::identity::Audit;
use crate::notifications::Notifications;
use crate::settings::Settings;
use crate::{Error, Result};

pub use manage::{CollectionDetails, CollectionShare, ShareGrantee};
pub use read::{CollectionChanges, EntryPage, Fetched, Filter, Occurring, Page, Span};
pub use schedule::Waiting;
pub use write::{Applied, Operation, Written};

const VISIBLE: &str = include_str!("../../../sql/port/visible.sql");
const MAX_PAGE_BYTES: i64 = 512 * 1024;
const MAX_ITEM_BYTES: i32 = 900 * 1024;
const MAX_ROWS: u32 = 500;
const MAX_COLLECTIONS_PER_CALL: usize = 100;

#[derive(Clone)]
pub(super) struct Dav {
    pub(super) collections: Collections,
    pub(super) calendars: Calendars,
}

impl Dav {
    pub(super) fn new(db: &PgPool) -> Self {
        let audit = Audit::new(db.clone(), Settings::new(db.clone()));
        let collections = Collections::new(db.clone(), Iam::new(db.clone(), audit));
        let notifications = Notifications::new(db.clone());
        Self {
            calendars: Calendars::new(collections.clone(), notifications),
            collections,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub collection: String,
    pub uid: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredObject {
    pub key: Key,
    pub etag: String,
    pub component: String,
    pub data: String,
    pub masked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionView {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub description: String,
    pub color: String,
    pub timezone: String,
    pub components: Vec<String>,
    pub role: Role,
    pub owner: String,
    pub owner_name: String,
    pub is_default: bool,
    pub token: String,
}

#[derive(sqlx::FromRow)]
struct Visible {
    #[sqlx(flatten)]
    collection: Collection,
    owner_username: String,
    owner_display_name: String,
    roles: Vec<String>,
}

pub(super) struct Held {
    collection: Collection,
    owner_username: String,
    owner_display_name: String,
    role: Role,
    grants: Grants,
}

impl Held {
    fn kind(&self) -> Kind {
        Kind::parse(&self.collection.kind)
    }

    fn sees_details(&self) -> bool {
        self.role.sees_details() && self.grants.details
    }

    fn can_write(&self) -> bool {
        self.role.can_write() && self.grants.write
    }

    fn rule(&self, class: &str) -> Visibility {
        match self.kind() {
            Kind::Calendar if self.sees_details() => visibility(self.role, class),
            Kind::Calendar => Visibility::Masked,
            Kind::AddressBook if self.sees_details() => Visibility::Full,
            Kind::AddressBook => Visibility::Hidden,
        }
    }

    fn shape(&self, object: Object) -> Result<Option<StoredObject>> {
        let (data, masked) = match self.rule(&object.class) {
            Visibility::Hidden => return Ok(None),
            Visibility::Full => (object.data, false),
            Visibility::Masked => (mask_text(&object.data)?, true),
        };
        Ok(Some(StoredObject {
            key: self.key(object.uid),
            etag: object.etag,
            component: object.component,
            data: if object.size > MAX_ITEM_BYTES {
                String::new()
            } else {
                data
            },
            masked,
        }))
    }

    fn key(&self, uid: String) -> Key {
        Key {
            collection: self.collection.id.to_string(),
            uid,
        }
    }

    fn view(&self) -> CollectionView {
        let collection = &self.collection;
        CollectionView {
            id: collection.id.to_string(),
            kind: self.kind(),
            name: collection.display_name.clone(),
            description: collection.description.clone(),
            color: collection.color.clone(),
            timezone: collection.timezone.clone(),
            components: collection.components.clone(),
            role: self.role,
            owner: collection.owner_id.to_string(),
            owner_name: self.owner_display_name.clone(),
            is_default: collection.is_default,
            token: collection.sync_seq.to_string(),
        }
    }
}

impl From<Error> for CapabilityError {
    fn from(error: Error) -> Self {
        match error {
            Error::NotFound => Self::NotFound,
            Error::Forbidden | Error::Unauthorized => Self::Denied,
            Error::Changed => Self::Conflict("changed".into()),
            Error::AlreadyExists(name) => Self::Conflict(format!("{name} already exists")),
            Error::Invalid { field, reason } => Self::Invalid(format!("{field}: {reason}")),
            Error::QuotaExceeded => Self::Limit("the quota is used up".into()),
            error @ (Error::Locked | Error::ParentMissing) => Self::Conflict(error.to_string()),
            error @ (Error::TeamFolderFull(_) | Error::Throttled) => Self::Limit(error.to_string()),
            other => {
                tracing::error!(error = %other, "a platform capability failed in the core");
                Self::Unavailable
            }
        }
    }
}

fn number(id: &str) -> CapabilityResult<i64> {
    id.parse().map_err(|_| CapabilityError::NotFound)
}

fn numbers(ids: &[String]) -> CapabilityResult<Vec<i64>> {
    if ids.len() > MAX_COLLECTIONS_PER_CALL {
        return Err(CapabilityError::Limit("too many collections".into()));
    }
    ids.iter().map(|id| number(id)).collect()
}

impl Capabilities {
    async fn visible(
        &self,
        actor: i64,
        ids: Option<&[i64]>,
        kind: Option<Kind>,
    ) -> CapabilityResult<Vec<Held>> {
        let rows: Vec<Visible> = sqlx::query_as(VISIBLE)
            .bind(actor)
            .bind(ids)
            .bind(kind.map(Kind::as_str))
            .fetch_all(&self.db)
            .await?;
        let mut found = Vec::with_capacity(rows.len());
        for row in rows {
            if let Some(held) = self.held(actor, row).await? {
                found.push(held);
            }
        }
        Ok(found)
    }

    async fn held(&self, actor: i64, row: Visible) -> CapabilityResult<Option<Held>> {
        let is_own = row.collection.owner_id == actor;
        let role = if is_own {
            Some(Role::Owner)
        } else {
            row.roles.iter().filter_map(|text| Role::parse(text)).max()
        };
        let Some(role) = role else {
            return Ok(None);
        };
        if role == Role::Busy && Kind::parse(&row.collection.kind) == Kind::AddressBook {
            return Ok(None);
        }
        let grants = self
            .dav
            .collections
            .grants(actor, row.collection.id, role)
            .await?;
        Ok(Some(Held {
            collection: row.collection,
            owner_username: row.owner_username,
            owner_display_name: row.owner_display_name,
            role,
            grants,
        }))
    }

    async fn held_all(&self, actor: i64, ids: &[i64]) -> CapabilityResult<Vec<Held>> {
        let found = self.visible(actor, Some(ids), None).await?;
        let is_missing = ids
            .iter()
            .any(|id| !found.iter().any(|held| held.collection.id == *id));
        if is_missing {
            Err(CapabilityError::NotFound)
        } else {
            Ok(found)
        }
    }

    async fn held_one(&self, actor: i64, id: &str) -> CapabilityResult<Held> {
        let ids = [number(id)?];
        self.held_all(actor, &ids)
            .await?
            .pop()
            .ok_or(CapabilityError::NotFound)
    }
}

fn holder(all: &[Held], id: i64) -> CapabilityResult<&Held> {
    all.iter()
        .find(|held| held.collection.id == id)
        .ok_or(CapabilityError::NotFound)
}
