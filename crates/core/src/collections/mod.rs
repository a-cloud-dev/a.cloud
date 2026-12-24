mod access;
mod additions;
mod objects;
mod roles;
mod sharing;
mod transfer;
pub mod vcard;
mod writing;

use sqlx::PgPool;

use crate::iam::Iam;
use crate::secret::unix_now;
use crate::{Error, Result};

pub use access::Access;
pub(crate) use access::level_of;
pub(crate) use additions::{Addition, add_in, are_new};
pub use objects::{Change, Changes, Head, Object, Stored};
pub use roles::{Grants, Role, home_uri, split_home_uri};
pub use sharing::{Grantee, ShareEntry, SharedWith};
pub use transfer::Transfer;
pub(crate) use writing::{remove_in, write_in};

const LIST: &str = include_str!("../../sql/collections/list.sql");
const FIND: &str = include_str!("../../sql/collections/find.sql");
const INSERT: &str = include_str!("../../sql/collections/insert.sql");
const COUNT: &str = include_str!("../../sql/collections/count.sql");
const UPDATE: &str = include_str!("../../sql/collections/update.sql");
const PRUNE_OLD: &str = include_str!("../../sql/collections/prune_old.sql");
const PRUNE_EXCESS: &str = include_str!("../../sql/collections/prune_excess.sql");
const DELETE: &str = include_str!("../../sql/collections/delete_collection.sql");
const ENSURE_DEFAULT: &str = "INSERT INTO dav_collections (owner_id, uri, display_name, is_default, created_at) VALUES ($1, $2, $3, TRUE, $4) ON CONFLICT DO NOTHING";
const DEFAULT_URI: &str = "contacts";
const DEFAULT_NAME: &str = "Contacts";
pub const MAX_COLLECTIONS: i64 = 100;
pub const MAX_OBJECT_BYTES: usize = 1024 * 1024;
pub const MAX_OBJECTS: i64 = 50_000;
pub const MAX_QUERY_ROWS: i64 = 5000;
pub const KEEP_CHANGES_SECONDS: i64 = 30 * 24 * 3600;
pub const KEEP_CHANGES_PER_COLLECTION: i64 = 10_000;
const MAX_URI_BYTES: usize = 255;
const MAX_TEXT_BYTES: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Collection {
    pub id: i64,
    pub owner_id: i64,
    pub uri: String,
    pub display_name: String,
    pub description: String,
    pub color: String,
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
}

#[derive(Clone, Debug, Default)]
pub struct CollectionPatch {
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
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

    pub(crate) async fn ensure_default(&self, user_id: i64) -> Result<()> {
        sqlx::query(ENSURE_DEFAULT)
            .bind(user_id)
            .bind(DEFAULT_URI)
            .bind(DEFAULT_NAME)
            .bind(unix_now())
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub(crate) async fn ensure_if_default(&self, user_id: i64, uri: &str) -> Result<()> {
        if uri == DEFAULT_URI {
            self.ensure_default(user_id).await?;
        }
        Ok(())
    }

    pub async fn list(&self, user_id: i64) -> Result<Vec<Collection>> {
        self.ensure_default(user_id).await?;
        Ok(sqlx::query_as(LIST)
            .bind(user_id)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn find(&self, user_id: i64, uri: &str) -> Result<Collection> {
        self.ensure_if_default(user_id, uri).await?;
        let found: Option<Collection> = sqlx::query_as(FIND)
            .bind(user_id)
            .bind(uri)
            .fetch_optional(&self.db)
            .await?;
        found.ok_or(Error::NotFound)
    }

    pub async fn create(&self, user_id: i64, new: NewCollection) -> Result<Collection> {
        validate_uri(&new.uri)?;
        validate_text("display_name", &new.display_name)?;
        validate_text("description", &new.description)?;
        self.list(user_id).await?;
        let count: i64 = sqlx::query_scalar(COUNT)
            .bind(user_id)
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
        sqlx::query_as(INSERT)
            .bind(user_id)
            .bind(&new.uri)
            .bind(name)
            .bind(&new.description)
            .bind(&new.color)
            .bind(unix_now())
            .fetch_one(&self.db)
            .await
            .map_err(|error| Error::from(error).or_exists(&new.uri))
    }

    pub async fn update(
        &self,
        user_id: i64,
        uri: &str,
        patch: CollectionPatch,
    ) -> Result<Collection> {
        let current = self.find(user_id, uri).await?;
        let display_name = patch.display_name.unwrap_or(current.display_name);
        let description = patch.description.unwrap_or(current.description);
        let color = patch.color.unwrap_or(current.color);
        validate_text("display_name", &display_name)?;
        validate_text("description", &description)?;
        Ok(sqlx::query_as(UPDATE)
            .bind(current.id)
            .bind(display_name)
            .bind(description)
            .bind(color)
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

    pub async fn delete(&self, user_id: i64, uri: &str) -> Result<()> {
        let current = self.find(user_id, uri).await?;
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
