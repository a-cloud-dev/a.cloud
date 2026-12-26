use sqlx::PgPool;

mod entries;
mod homes;
mod limits;
pub(crate) mod rows;
pub(crate) mod sql;
pub(crate) mod transfer;
pub(crate) mod txn;

pub use acloud_files::Permissions;

use crate::Result;
use crate::iam::Iam;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Node {
    pub id: i64,
    pub owner_id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub is_dir: bool,
    pub size: i64,
    pub mime: String,
    pub(crate) blob: Option<String>,
    pub etag: String,
    pub mtime: i64,
    pub created_at: i64,
    pub trashed_at: Option<i64>,
    pub checksum: Option<String>,
    pub modified_by: Option<i64>,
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

#[derive(Clone)]
pub struct Files {
    db: PgPool,
    gate: txn::Gate,
    iam: Iam,
}

impl Files {
    pub(crate) fn new(db: PgPool, iam: Iam) -> Self {
        Self {
            iam,
            db,
            gate: txn::Gate::default(),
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
}
