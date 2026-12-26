use std::sync::Arc;

use acloud_base::{Ctx, Keys};
use acloud_files::locks::{Spot, require_free};
use sqlx::PgPool;

mod activity;
pub use activity::Activity;
pub(crate) use activity::record_in;
mod comments;
pub use comments::Comment;
mod limits;
mod mounts;
mod places;
mod previews;
pub use places::Place;
pub use previews::{PreviewPainter, Previews};
pub use read::PlaceFilter;
mod picking;
pub use picking::Picking;
pub(crate) mod names;
pub mod paging;
pub use names::{FORBIDDEN_CHARACTERS, FORBIDDEN_EXTENSIONS, FORBIDDEN_NAMES};
mod entries;
pub(crate) use entries::unreadable;
mod folders;
mod read;
mod relocate;
mod resolve;
pub(crate) mod rows;
pub(crate) mod sql;
pub(crate) mod transfer;
mod trash;
pub(crate) mod txn;
mod versions;
mod window;
pub use window::{Window, window_of_entries};
mod write;
pub(crate) use folders::Naming;
pub use write::Session;

use crate::iam::Iam;
use crate::{Error, Result};
use acloud_files::blobs::{Blobs, StoredBlob};

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Node {
    pub id: i64,
    pub owner_id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub is_dir: bool,
    pub size: i64,
    pub mime: String,
    pub blob: Option<String>,
    pub etag: String,
    pub mtime: i64,
    pub created_at: i64,
    pub trashed_at: Option<i64>,
    pub checksum: Option<String>,
    pub modified_by: Option<i64>,
}

impl Node {
    pub fn content(&self) -> Result<&str> {
        if self.is_dir {
            return Err(Error::NotFound);
        }
        self.blob.as_deref().ok_or(Error::Forbidden)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permissions(i32);

impl Permissions {
    pub const READ: Self = Self(1);
    pub const UPDATE: Self = Self(2);
    pub const CREATE: Self = Self(4);
    pub const DELETE: Self = Self(8);
    pub const SHARE: Self = Self(16);
    pub const VIEWER: Self = Self(1);
    pub const EDITOR: Self = Self(15);
    pub const ALL: Self = Self(31);

    pub const fn from_bits(bits: i32) -> Self {
        Self(bits & Self::ALL.0)
    }

    pub const fn bits(self) -> i32 {
        self.0
    }

    pub const fn allows(self, needed: Self) -> bool {
        self.0 & needed.0 == needed.0
    }

    pub const fn require(self, needed: Self) -> Result<()> {
        if self.allows(needed) {
            Ok(())
        } else {
            Err(Error::Forbidden)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub node: Node,
    pub name: String,
    pub permissions: Permissions,
    pub owner_username: String,
    pub owner_name: String,
    pub modified_by_name: Option<String>,
    pub modified_by_username: Option<String>,
    pub is_mount: bool,
    pub is_starred: bool,
    pub is_shared: bool,
    pub has_preview: bool,
    pub team_id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crumb {
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Version {
    pub id: i64,
    pub node_id: i64,
    pub blob: String,
    pub size: i64,
    pub mtime: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub used: i64,
    pub trashed: i64,
    pub versions: i64,
    pub quota: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Put {
    pub parent_id: i64,
    pub name: String,
    pub blob: StoredBlob,
    pub mtime: Option<i64>,
    pub condition: Condition,
    pub checksum: Option<String>,
}

impl Put {
    pub fn new(parent_id: i64, name: impl Into<String>, blob: StoredBlob) -> Self {
        Self {
            parent_id,
            name: name.into(),
            blob,
            mtime: None,
            condition: Condition::None,
            checksum: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Condition {
    #[default]
    None,
    MustNotExist,
    EtagIs(String),
}

#[derive(Clone, Debug)]
pub struct Target {
    pub parent_id: i64,
    pub name: String,
    pub is_overwrite: bool,
}

#[derive(Clone, Debug)]
pub struct Written {
    pub entry: Entry,
    pub is_created: bool,
}

#[derive(Clone)]
pub struct Files {
    db: PgPool,
    blobs: Blobs,
    gate: txn::Gate,
    tokens: Option<Arc<[String]>>,
    iam: Iam,
}

impl Files {
    pub(crate) fn new(db: PgPool, blobs: Blobs, iam: Iam) -> Self {
        Self {
            iam,
            db,
            blobs,
            gate: txn::Gate::default(),
            tokens: None,
        }
    }

    #[must_use]
    pub fn holding(&self, tokens: Vec<String>) -> Self {
        Self {
            tokens: Some(tokens.into()),
            ..self.clone()
        }
    }

    pub(crate) async fn require_unlocked(
        &self,
        locked: &mut txn::Locked,
        user_id: i64,
        spots: &[Spot],
    ) -> Result<()> {
        require_free(&mut locked.tx, &self.ctx(user_id), spots).await
    }

    fn ctx(&self, user_id: i64) -> Ctx<'_> {
        Ctx {
            keys: self.tokens.as_deref().map_or(Keys::OfPerson, Keys::Tokens),
            ..Ctx::person(user_id, &self.iam)
        }
    }

    pub(crate) const fn gate(&self) -> &txn::Gate {
        &self.gate
    }

    pub(crate) async fn begin_locked(&self, user_id: i64, ids: &[i64]) -> Result<txn::Locked> {
        txn::begin_locked(&self.db, &self.gate, &self.iam, user_id, ids).await
    }

    pub(crate) async fn begin_owner(&self, owner_id: i64) -> Result<txn::Locked> {
        txn::begin_owner(&self.db, &self.gate, owner_id).await
    }

    pub fn blobs(&self) -> &Blobs {
        &self.blobs
    }
}
