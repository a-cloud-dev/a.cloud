use sqlx::PgPool;

use super::{
    Collection, Collections, Kind, MAX_OBJECT_BYTES, MAX_OBJECTS, MAX_QUERY_ROWS, ical,
    validate_uri, vcard,
};
use crate::files::Condition;
use crate::secret::{fresh_etag, unix_now};
use crate::{Error, Result};

const HEADS: &str = include_str!("../../sql/collections/heads.sql");
const OBJECT: &str = include_str!("../../sql/collections/object.sql");
const OBJECT_BY_UID: &str = include_str!("../../sql/collections/object_by_uid.sql");
const BY_UID: &str = include_str!("../../sql/collections/by_uid.sql");
const UPSERT: &str = include_str!("../../sql/collections/upsert.sql");
const REMOVE: &str = include_str!("../../sql/collections/delete_object.sql");
const OBJECT_COUNT: &str = include_str!("../../sql/collections/object_count.sql");
const MULTIGET: &str = include_str!("../../sql/collections/multiget.sql");
const RANGE: &str = include_str!("../../sql/collections/range.sql");
const SEARCH: &str = include_str!("../../sql/collections/search.sql");
const TEXT_SEARCH: &str = include_str!("../../sql/collections/text_search.sql");
const CHANGES: &str = include_str!("../../sql/collections/changes.sql");
const BUMP: &str = include_str!("../../sql/collections/bump.sql");
const LOG: &str = include_str!("../../sql/collections/log_change.sql");
const LOCK: &str = include_str!("../../sql/collections/lock.sql");

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Head {
    pub uri: String,
    pub etag: String,
    pub size: i32,
    pub component: String,
    pub class: String,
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
    pub component: String,
    pub first_start: Option<i64>,
    pub last_end: Option<i64>,
    pub is_recurring: bool,
    pub class: String,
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

pub(super) struct Prepared {
    pub(super) uid: String,
    pub(super) component: String,
    pub(super) first_start: Option<i64>,
    pub(super) last_end: Option<i64>,
    pub(super) is_recurring: bool,
    pub(super) class: String,
    pub(super) search_text: String,
}

pub(super) fn prepare(kind: Kind, data: &str) -> Result<Prepared> {
    if data.len() > MAX_OBJECT_BYTES {
        return Err(Error::invalid("data", "the object is too large"));
    }
    match kind {
        Kind::Calendar => {
            let found = ical::extract(data)?;
            Ok(Prepared {
                uid: found.uid,
                component: found.component,
                first_start: found.first_start,
                last_end: found.last_end,
                is_recurring: found.is_recurring,
                class: found.class,
                search_text: found.search_text,
            })
        }
        Kind::AddressBook => {
            let found = vcard::extract(data)?;
            Ok(Prepared {
                uid: found.uid,
                component: "VCARD".to_owned(),
                first_start: None,
                last_end: None,
                is_recurring: false,
                class: "PUBLIC".to_owned(),
                search_text: found.search_text,
            })
        }
    }
}

fn check_condition(condition: &Condition, existing: Option<&Object>) -> Result<()> {
    match (condition, existing) {
        (Condition::None, _) | (Condition::MustNotExist, None) => Ok(()),
        (Condition::EtagIs(etag), Some(object)) if &object.etag == etag => Ok(()),
        _ => Err(Error::Changed),
    }
}

async fn locked(
    db: &PgPool,
    user_id: i64,
    kind: Kind,
    uri: &str,
) -> Result<(sqlx::Transaction<'static, sqlx::Postgres>, Collection)> {
    let mut tx = db.begin().await?;
    let found: Option<Collection> = sqlx::query_as(LOCK)
        .bind(user_id)
        .bind(kind.as_str())
        .bind(uri)
        .fetch_optional(&mut *tx)
        .await?;
    Ok((tx, found.ok_or(Error::NotFound)?))
}

pub(super) async fn record(
    tx: &mut sqlx::PgConnection,
    collection_id: i64,
    uri: &str,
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
        .execute(tx)
        .await?;
    Ok(())
}

impl Collections {
    pub async fn heads(&self, user_id: i64, kind: Kind, uri: &str) -> Result<Vec<Head>> {
        let collection = self.find(user_id, kind, uri).await?;
        Ok(sqlx::query_as(HEADS)
            .bind(collection.id)
            .fetch_all(self.pool())
            .await?)
    }

    pub async fn object(
        &self,
        user_id: i64,
        kind: Kind,
        uri: &str,
        object_uri: &str,
    ) -> Result<Object> {
        let collection = self.find(user_id, kind, uri).await?;
        let found: Option<Object> = sqlx::query_as(OBJECT)
            .bind(collection.id)
            .bind(object_uri)
            .fetch_optional(self.pool())
            .await?;
        found.ok_or(Error::NotFound)
    }

    pub async fn object_by_uid(
        &self,
        user_id: i64,
        kind: Kind,
        uri: &str,
        uid: &str,
    ) -> Result<Object> {
        let collection = self.find(user_id, kind, uri).await?;
        let found: Option<Object> = sqlx::query_as(OBJECT_BY_UID)
            .bind(collection.id)
            .bind(uid)
            .fetch_optional(self.pool())
            .await?;
        found.ok_or(Error::NotFound)
    }

    pub async fn put(
        &self,
        user_id: i64,
        kind: Kind,
        uri: &str,
        object_uri: &str,
        data: &str,
        condition: Condition,
    ) -> Result<Stored> {
        validate_uri(object_uri)?;
        let prepared = prepare(kind, data)?;
        self.ensure_if_default(user_id, kind, uri).await?;
        let (mut tx, collection) = locked(self.pool(), user_id, kind, uri).await?;
        let existing: Option<Object> = sqlx::query_as(OBJECT)
            .bind(collection.id)
            .bind(object_uri)
            .fetch_optional(&mut *tx)
            .await?;
        check_condition(&condition, existing.as_ref())?;
        let clash: Option<String> = sqlx::query_scalar(BY_UID)
            .bind(collection.id)
            .bind(&prepared.uid)
            .bind(object_uri)
            .fetch_optional(&mut *tx)
            .await?;
        if clash.is_some() {
            return Err(Error::AlreadyExists(prepared.uid));
        }
        if existing.is_none() {
            let count: i64 = sqlx::query_scalar(OBJECT_COUNT)
                .bind(collection.id)
                .fetch_one(&mut *tx)
                .await?;
            if count >= MAX_OBJECTS {
                return Err(Error::QuotaExceeded);
            }
        }
        let object: Object = sqlx::query_as(UPSERT)
            .bind(collection.id)
            .bind(object_uri)
            .bind(&prepared.uid)
            .bind(fresh_etag())
            .bind(data)
            .bind(i32::try_from(data.len()).unwrap_or(i32::MAX))
            .bind(&prepared.component)
            .bind(prepared.first_start)
            .bind(prepared.last_end)
            .bind(prepared.is_recurring)
            .bind(&prepared.search_text)
            .bind(unix_now())
            .bind(&prepared.class)
            .fetch_one(&mut *tx)
            .await?;
        record(&mut tx, collection.id, object_uri, false).await?;
        tx.commit().await?;
        Ok(Stored {
            object,
            is_created: existing.is_none(),
        })
    }

    pub async fn remove(
        &self,
        user_id: i64,
        kind: Kind,
        uri: &str,
        object_uri: &str,
        if_match: Option<&str>,
    ) -> Result<()> {
        self.ensure_if_default(user_id, kind, uri).await?;
        let (mut tx, collection) = locked(self.pool(), user_id, kind, uri).await?;
        let existing: Option<Object> = sqlx::query_as(OBJECT)
            .bind(collection.id)
            .bind(object_uri)
            .fetch_optional(&mut *tx)
            .await?;
        let existing = existing.ok_or(Error::NotFound)?;
        if if_match.is_some_and(|etag| etag != existing.etag) {
            return Err(Error::Changed);
        }
        sqlx::query(REMOVE)
            .bind(collection.id)
            .bind(object_uri)
            .execute(&mut *tx)
            .await?;
        record(&mut tx, collection.id, object_uri, true).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn multiget(
        &self,
        user_id: i64,
        kind: Kind,
        uri: &str,
        object_uris: &[String],
    ) -> Result<Vec<Object>> {
        let collection = self.find(user_id, kind, uri).await?;
        Ok(sqlx::query_as(MULTIGET)
            .bind(collection.id)
            .bind(object_uris)
            .fetch_all(self.pool())
            .await?)
    }

    pub async fn in_range(
        &self,
        user_id: i64,
        uri: &str,
        component: Option<&str>,
        range: Option<(i64, i64)>,
    ) -> Result<Vec<Object>> {
        let collection = self.find(user_id, Kind::Calendar, uri).await?;
        Ok(sqlx::query_as(RANGE)
            .bind(collection.id)
            .bind(component)
            .bind(range.map(|(start, _)| start))
            .bind(range.map(|(_, end)| end))
            .bind(MAX_QUERY_ROWS)
            .fetch_all(self.pool())
            .await?)
    }

    pub async fn text_search(
        &self,
        user_id: i64,
        kind: Kind,
        uri: &str,
        component: &str,
        term: &str,
    ) -> Result<Vec<Object>> {
        let collection = self.find(user_id, kind, uri).await?;
        Ok(sqlx::query_as(TEXT_SEARCH)
            .bind(collection.id)
            .bind(component)
            .bind(term.to_lowercase())
            .bind(MAX_QUERY_ROWS)
            .fetch_all(self.pool())
            .await?)
    }

    pub async fn search(
        &self,
        user_id: i64,
        kind: Kind,
        uri: &str,
        term: Option<&str>,
    ) -> Result<Vec<Object>> {
        let collection = self.find(user_id, kind, uri).await?;
        Ok(sqlx::query_as(SEARCH)
            .bind(collection.id)
            .bind(term.map(str::to_lowercase))
            .bind(MAX_QUERY_ROWS)
            .fetch_all(self.pool())
            .await?)
    }

    pub async fn changes_since(
        &self,
        user_id: i64,
        kind: Kind,
        uri: &str,
        since: i64,
    ) -> Result<Changes> {
        let collection = self.find(user_id, kind, uri).await?;
        let is_pruned = since != 0 && since < collection.changes_floor;
        if since < 0 || since > collection.sync_seq || is_pruned {
            return Err(Error::invalid("sync-token", "unknown sync token"));
        }
        let changed: Vec<Change> = if since == 0 {
            self.heads(user_id, kind, uri)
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
