mod access;
mod additions;
mod batch;
pub mod ical;
mod objects;
mod prepared;
mod roles;
mod sharing;
mod transfer;
pub mod vcard;

use sqlx::PgPool;

use crate::iam::Iam;
use crate::secret::unix_now;
use crate::{Error, Result};

pub use access::Access;
pub(crate) use access::level_of;
pub(crate) use additions::{Addition, add_in, are_new};
pub use batch::{Action, Done, Op};
pub(crate) use batch::{remove_in, write_in};
pub use objects::{Change, Changes, Head, Object, Stored};
pub use roles::{Grants, Role, Target, home_uri, split_home_uri};
pub use sharing::{Grantee, ShareEntry, SharedWith};
pub use transfer::Transfer;

const LIST: &str = include_str!("../../sql/collections/list.sql");
const FIND: &str = include_str!("../../sql/collections/find.sql");
const INSERT: &str = include_str!("../../sql/collections/insert.sql");
const COUNT: &str = include_str!("../../sql/collections/count.sql");
const UPDATE: &str = include_str!("../../sql/collections/update.sql");
const PRUNE_OLD: &str = include_str!("../../sql/collections/prune_old.sql");
const PRUNE_EXCESS: &str = include_str!("../../sql/collections/prune_excess.sql");
const DELETE: &str = include_str!("../../sql/collections/delete_collection.sql");
const ENSURE_DEFAULT: &str = "INSERT INTO dav_collections (owner_id, kind, uri, display_name, components, is_default, created_at) VALUES ($1, $2, $3, $4, $5, TRUE, $6) ON CONFLICT DO NOTHING";
pub const MAX_COLLECTIONS: i64 = 100;
pub const MAX_OBJECT_BYTES: usize = 1024 * 1024;
pub const MAX_OBJECTS: i64 = 50_000;
pub const MAX_QUERY_ROWS: i64 = 5000;
pub const KEEP_CHANGES_SECONDS: i64 = 30 * 24 * 3600;
pub const KEEP_CHANGES_PER_COLLECTION: i64 = 10_000;
const MAX_URI_BYTES: usize = 255;
const MAX_TEXT_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Calendar,
    AddressBook,
}

impl Kind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Calendar => "calendar",
            Self::AddressBook => "addressbook",
        }
    }

    pub fn parse(text: &str) -> Self {
        if text == "addressbook" {
            Self::AddressBook
        } else {
            Self::Calendar
        }
    }

    const fn default_uri(self) -> &'static str {
        match self {
            Self::Calendar => "personal",
            Self::AddressBook => "contacts",
        }
    }

    const fn default_name(self) -> &'static str {
        match self {
            Self::Calendar => "Personal",
            Self::AddressBook => "Contacts",
        }
    }

    fn default_components(self) -> Vec<String> {
        match self {
            Self::Calendar => ["VEVENT", "VTODO", "VJOURNAL"].map(str::to_owned).to_vec(),
            Self::AddressBook => Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Collection {
    pub id: i64,
    pub owner_id: i64,
    pub kind: String,
    pub uri: String,
    pub display_name: String,
    pub description: String,
    pub color: String,
    pub timezone: String,
    pub components: Vec<String>,
    pub sync_seq: i64,
    pub changes_floor: i64,
    pub is_default: bool,
    pub created_at: i64,
}

#[derive(Clone, Debug, Default)]
pub struct NewCollection {
    pub uri: String,
    pub display_name: String,
    pub description: String,
    pub color: String,
    pub timezone: String,
    pub components: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct CollectionPatch {
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub timezone: Option<String>,
}

#[derive(Clone)]
pub struct Collections {
    db: PgPool,
    iam: Iam,
}

pub(crate) fn validate_uri(uri: &str) -> Result<()> {
    let is_bad = uri.is_empty()
        || uri.len() > MAX_URI_BYTES
        || uri == "."
        || uri == ".."
        || uri.contains('/')
        || uri.contains("_shared_by_")
        || uri.chars().any(char::is_control);
    if is_bad {
        return Err(Error::invalid(
            "uri",
            "use 1 to 255 characters without slashes",
        ));
    }
    Ok(())
}

fn validate_text(field: &'static str, text: &str) -> Result<()> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(Error::invalid(field, "too long"));
    }
    Ok(())
}

impl Collections {
    pub(crate) const fn new(db: PgPool, iam: Iam) -> Self {
        Self { db, iam }
    }

    pub(crate) const fn pool(&self) -> &PgPool {
        &self.db
    }

    pub(crate) async fn ensure_default(&self, user_id: i64, kind: Kind) -> Result<()> {
        sqlx::query(ENSURE_DEFAULT)
            .bind(user_id)
            .bind(kind.as_str())
            .bind(kind.default_uri())
            .bind(kind.default_name())
            .bind(kind.default_components())
            .bind(unix_now())
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub(crate) async fn ensure_if_default(
        &self,
        user_id: i64,
        kind: Kind,
        uri: &str,
    ) -> Result<()> {
        if uri == kind.default_uri() {
            self.ensure_default(user_id, kind).await?;
        }
        Ok(())
    }

    pub async fn list(&self, user_id: i64, kind: Kind) -> Result<Vec<Collection>> {
        self.ensure_default(user_id, kind).await?;
        Ok(sqlx::query_as(LIST)
            .bind(user_id)
            .bind(kind.as_str())
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn find(&self, user_id: i64, kind: Kind, uri: &str) -> Result<Collection> {
        self.ensure_if_default(user_id, kind, uri).await?;
        let found: Option<Collection> = sqlx::query_as(FIND)
            .bind(user_id)
            .bind(kind.as_str())
            .bind(uri)
            .fetch_optional(&self.db)
            .await?;
        found.ok_or(Error::NotFound)
    }

    pub async fn create(&self, user_id: i64, kind: Kind, new: NewCollection) -> Result<Collection> {
        validate_uri(&new.uri)?;
        validate_text("display_name", &new.display_name)?;
        validate_text("description", &new.description)?;
        self.list(user_id, kind).await?;
        let count: i64 = sqlx::query_scalar(COUNT)
            .bind(user_id)
            .bind(kind.as_str())
            .fetch_one(&self.db)
            .await?;
        if count >= MAX_COLLECTIONS {
            return Err(Error::QuotaExceeded);
        }
        let name = if new.display_name.is_empty() {
            new.uri.clone()
        } else {
            new.display_name.clone()
        };
        let components = if new.components.is_empty() {
            kind.default_components()
        } else {
            new.components
        };
        sqlx::query_as(INSERT)
            .bind(user_id)
            .bind(kind.as_str())
            .bind(&new.uri)
            .bind(name)
            .bind(&new.description)
            .bind(&new.color)
            .bind(&new.timezone)
            .bind(components)
            .bind(false)
            .bind(unix_now())
            .fetch_one(&self.db)
            .await
            .map_err(|error| Error::from(error).or_exists(&new.uri))
    }

    pub async fn update(
        &self,
        user_id: i64,
        kind: Kind,
        uri: &str,
        patch: CollectionPatch,
    ) -> Result<Collection> {
        let current = self.find(user_id, kind, uri).await?;
        let display_name = patch.display_name.unwrap_or(current.display_name);
        let description = patch.description.unwrap_or(current.description);
        let color = patch.color.unwrap_or(current.color);
        let timezone = patch.timezone.unwrap_or(current.timezone);
        validate_text("display_name", &display_name)?;
        validate_text("description", &description)?;
        Ok(sqlx::query_as(UPDATE)
            .bind(current.id)
            .bind(display_name)
            .bind(description)
            .bind(color)
            .bind(timezone)
            .fetch_one(&self.db)
            .await?)
    }

    pub async fn prune_changes(&self) -> Result<u64> {
        let mut tx = self.db.begin().await?;
        let old = sqlx::query(PRUNE_OLD)
            .bind(unix_now() - KEEP_CHANGES_SECONDS)
            .execute(&mut *tx)
            .await?;
        let excess = sqlx::query(PRUNE_EXCESS)
            .bind(KEEP_CHANGES_PER_COLLECTION)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(old.rows_affected() + excess.rows_affected())
    }

    pub async fn delete(&self, user_id: i64, kind: Kind, uri: &str) -> Result<()> {
        let current = self.find(user_id, kind, uri).await?;
        if current.is_default {
            return Err(Error::Forbidden);
        }
        sqlx::query(DELETE)
            .bind(current.id)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
