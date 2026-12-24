mod additions;
mod changes;
mod content;
mod manage;
mod read;
mod write;

use sqlx::PgPool;

use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::Error;
use crate::collections::{Collection, Collections, Grants, Object, Role};
use crate::iam::Iam;
use crate::identity::Audit;
use crate::settings::Settings;

pub use manage::{CollectionDetails, CollectionShare, ShareGrantee};
pub use read::{CollectionChanges, EntryPage, Fetched, Filter, Page};
pub use write::{Operation, Written};

const VISIBLE: &str = include_str!("../../../sql/port/visible.sql");
const MAX_PAGE_BYTES: i64 = 512 * 1024;
const MAX_ITEM_BYTES: usize = 900 * 1024;
const MAX_ROWS: u32 = 500;
const MAX_COLLECTIONS_PER_CALL: usize = 100;

#[derive(Clone)]
pub(super) struct Dav {
    pub(super) collections: Collections,
}

impl Dav {
    pub(super) fn new(db: &PgPool) -> Self {
        let audit = Audit::new(db.clone(), Settings::new(db.clone()));
        Self {
            collections: Collections::new(db.clone(), Iam::new(db.clone(), audit)),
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
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionView {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: String,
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
    fn sees_details(&self) -> bool {
        self.grants.details
    }

    fn can_write(&self) -> bool {
        self.role.can_write() && self.grants.write
    }

    fn shape(&self, object: Object) -> Option<StoredObject> {
        self.stored(object.uid, object.etag, object.data)
    }

    fn stored(&self, uid: String, etag: String, mut data: String) -> Option<StoredObject> {
        if !self.sees_details() {
            return None;
        }
        if data.len() > MAX_ITEM_BYTES {
            data.clear();
        }
        Some(StoredObject {
            key: self.key(uid),
            etag,
            data,
        })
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
            name: collection.display_name.clone(),
            description: collection.description.clone(),
            color: collection.color.clone(),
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
    async fn visible(&self, actor: i64, ids: Option<&[i64]>) -> CapabilityResult<Vec<Held>> {
        let rows: Vec<Visible> = sqlx::query_as(VISIBLE)
            .bind(actor)
            .bind(ids)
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
        let found = self.visible(actor, Some(ids)).await?;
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
