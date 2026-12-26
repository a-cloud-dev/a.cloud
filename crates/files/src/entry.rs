use acloud_base::{Error, Result};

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
}

impl Node {
    pub fn content(&self) -> Result<&str> {
        if self.is_dir {
            return Err(Error::NotFound);
        }
        self.blob.as_deref().ok_or(Error::Forbidden)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub id: i64,
    pub username: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub node: Node,
    pub name: String,
    pub permissions: Permissions,
    pub owner: Person,
    pub modified_by: Option<Person>,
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
    pub is_dir: bool,
    pub is_team: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permissions(i32);

impl Permissions {
    pub const READ: Self = Self(1);
    pub const UPDATE: Self = Self(2);
    pub const CREATE: Self = Self(4);
    pub const DELETE: Self = Self(8);
    pub const SHARE: Self = Self(16);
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
