use sqlx::PgPool;

use super::writing::{remove_in, write_in};
use super::{Collection, Collections, MAX_QUERY_ROWS};
use crate::files::Condition;
use crate::secret::unix_now;
use crate::{Error, Result};

const HEADS: &str = include_str!("../../sql/collections/heads.sql");
const OBJECT: &str = include_str!("../../sql/collections/object.sql");
const MULTIGET: &str = include_str!("../../sql/collections/multiget.sql");
const SEARCH: &str = include_str!("../../sql/collections/search.sql");
const CHANGES: &str = include_str!("../../sql/collections/changes.sql");
const BUMP: &str = include_str!("../../sql/collections/bump.sql");
const LOG: &str = include_str!("../../sql/collections/log_change.sql");
const LOCK: &str = include_str!("../../sql/collections/lock.sql");

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Head {
    pub uri: String,
    pub etag: String,
    pub size: i32,
    pub modified_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Object {
    pub id: i64,
    pub collection_id: i64,
    pub uri: String,
    pub uid: String,
    pub etag: String,
    pub data: String,
    pub size: i32,
    pub created_at: i64,
    pub modified_at: i64,
}

#[derive(Clone, Debug)]
pub struct Stored {
    pub object: Object,
    pub is_created: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Change {
    pub uri: String,
    pub seq: i64,
    pub is_deleted: bool,
}

#[derive(Clone, Debug)]
pub struct Changes {
    pub token: i64,
    pub changed: Vec<Change>,
}

async fn locked(
    db: &PgPool,
    user_id: i64,
    uri: &str,
) -> Result<(sqlx::Transaction<'static, sqlx::Postgres>, Collection)> {
    let mut tx = db.begin().await?;
    let found: Option<Collection> = sqlx::query_as(LOCK)
        .bind(user_id)
        .bind(uri)
        .fetch_optional(&mut *tx)
        .await?;
    Ok((tx, found.ok_or(Error::NotFound)?))
}

pub(super) async fn record(
    tx: &mut sqlx::PgConnection,
    collection_id: i64,
    uri: &str,
    uid: &str,
    is_deleted: bool,
) -> Result<()> {
    let seq: i64 = sqlx::query_scalar(BUMP)
        .bind(collection_id)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query(LOG)
        .bind(collection_id)
        .bind(seq)
        .bind(uri)
        .bind(is_deleted)
        .bind(unix_now())
        .bind(uid)
        .execute(tx)
        .await?;
    Ok(())
}

impl Collections {
    pub async fn heads(&self, user_id: i64, uri: &str) -> Result<Vec<Head>> {
        let collection = self.find(user_id, uri).await?;
        Ok(sqlx::query_as(HEADS)
            .bind(collection.id)
            .fetch_all(self.pool())
            .await?)
    }

    pub async fn object(&self, user_id: i64, uri: &str, object_uri: &str) -> Result<Object> {
        let collection = self.find(user_id, uri).await?;
        let found: Option<Object> = sqlx::query_as(OBJECT)
            .bind(collection.id)
            .bind(object_uri)
            .fetch_optional(self.pool())
            .await?;
        found.ok_or(Error::NotFound)
    }

    pub async fn put(
        &self,
        user_id: i64,
        uri: &str,
        object_uri: &str,
        data: &str,
        condition: Condition,
    ) -> Result<Stored> {
        self.ensure_if_default(user_id, uri).await?;
        let (mut tx, collection) = locked(self.pool(), user_id, uri).await?;
        let (existing, object) =
            write_in(&mut tx, &collection, object_uri, data, &condition).await?;
        tx.commit().await?;
        Ok(Stored {
            object,
            is_created: existing.is_none(),
        })
    }

    pub async fn remove(
        &self,
        user_id: i64,
        uri: &str,
        object_uri: &str,
        if_match: Option<&str>,
    ) -> Result<()> {
        self.ensure_if_default(user_id, uri).await?;
        let (mut tx, collection) = locked(self.pool(), user_id, uri).await?;
        remove_in(&mut tx, &collection, object_uri, if_match).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn multiget(
        &self,
        user_id: i64,
        uri: &str,
        object_uris: &[String],
    ) -> Result<Vec<Object>> {
        let collection = self.find(user_id, uri).await?;
        Ok(sqlx::query_as(MULTIGET)
            .bind(collection.id)
            .bind(object_uris)
            .fetch_all(self.pool())
            .await?)
    }

    pub async fn search(&self, user_id: i64, uri: &str, term: Option<&str>) -> Result<Vec<Object>> {
        let collection = self.find(user_id, uri).await?;
        Ok(sqlx::query_as(SEARCH)
            .bind(collection.id)
            .bind(term.map(str::to_lowercase))
            .bind(MAX_QUERY_ROWS)
            .fetch_all(self.pool())
            .await?)
    }

    pub async fn changes_since(&self, user_id: i64, uri: &str, since: i64) -> Result<Changes> {
        let collection = self.find(user_id, uri).await?;
        let is_pruned = since != 0 && since < collection.changes_floor;
        if since < 0 || since > collection.sync_seq || is_pruned {
            return Err(Error::invalid("sync-token", "unknown sync token"));
        }
        let changed: Vec<Change> = if since == 0 {
            self.heads(user_id, uri)
                .await?
                .into_iter()
                .map(|head| Change {
                    uri: head.uri,
                    seq: 0,
                    is_deleted: false,
                })
                .collect()
        } else {
            sqlx::query_as(CHANGES)
                .bind(collection.id)
                .bind(since)
                .fetch_all(self.pool())
                .await?
        };
        Ok(Changes {
            token: collection.sync_seq,
            changed,
        })
    }
}
