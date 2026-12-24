use sqlx::{Postgres, Transaction};

use super::objects::{Object, record};
use super::{Collection, MAX_OBJECTS, vcard};
use crate::files::Condition;
use crate::secret::{fresh_etag, unix_now};
use crate::{Error, Result};

const OBJECT: &str = include_str!("../../sql/collections/object.sql");
const BY_UID: &str = include_str!("../../sql/collections/by_uid.sql");
const UPSERT: &str = include_str!("../../sql/collections/upsert.sql");
const REMOVE: &str = include_str!("../../sql/collections/delete_object.sql");
const OBJECT_COUNT: &str = include_str!("../../sql/collections/object_count.sql");

pub(super) async fn fetch(
    tx: &mut Transaction<'_, Postgres>,
    collection: i64,
    uri: &str,
) -> Result<Option<Object>> {
    Ok(sqlx::query_as(OBJECT)
        .bind(collection)
        .bind(uri)
        .fetch_optional(&mut **tx)
        .await?)
}

fn check_condition(condition: &Condition, existing: Option<&Object>) -> Result<()> {
    match (condition, existing) {
        (Condition::None, _) | (Condition::MustNotExist, None) => Ok(()),
        (Condition::EtagIs(etag), Some(object)) if &object.etag == etag => Ok(()),
        _ => Err(Error::Changed),
    }
}

pub(crate) async fn write_in(
    tx: &mut Transaction<'_, Postgres>,
    collection: &Collection,
    uri: &str,
    data: &str,
    condition: &Condition,
) -> Result<(Option<Object>, Object)> {
    super::validate_uri(uri)?;
    let prepared = vcard::extract(data)?;
    let existing = fetch(tx, collection.id, uri).await?;
    check_condition(condition, existing.as_ref())?;
    let clash: Option<String> = sqlx::query_scalar(BY_UID)
        .bind(collection.id)
        .bind(&prepared.uid)
        .bind(uri)
        .fetch_optional(&mut **tx)
        .await?;
    if clash.is_some() {
        return Err(Error::AlreadyExists(prepared.uid));
    }
    if existing.is_none() {
        let count: i64 = sqlx::query_scalar(OBJECT_COUNT)
            .bind(collection.id)
            .fetch_one(&mut **tx)
            .await?;
        if count >= MAX_OBJECTS {
            return Err(Error::QuotaExceeded);
        }
    }
    let object: Object = sqlx::query_as(UPSERT)
        .bind(collection.id)
        .bind(uri)
        .bind(&prepared.uid)
        .bind(fresh_etag())
        .bind(data)
        .bind(i32::try_from(data.len()).unwrap_or(i32::MAX))
        .bind(&prepared.search_text)
        .bind(unix_now())
        .bind(&prepared.title)
        .bind(&prepared.categories)
        .fetch_one(&mut **tx)
        .await?;
    record(tx, collection.id, uri, &prepared.uid, false).await?;
    Ok((existing, object))
}

pub(crate) async fn remove_in(
    tx: &mut Transaction<'_, Postgres>,
    collection: &Collection,
    uri: &str,
    if_match: Option<&str>,
) -> Result<Object> {
    let existing = fetch(tx, collection.id, uri)
        .await?
        .ok_or(Error::NotFound)?;
    if if_match.is_some_and(|etag| etag != existing.etag) {
        return Err(Error::Changed);
    }
    sqlx::query(REMOVE)
        .bind(collection.id)
        .bind(uri)
        .execute(&mut **tx)
        .await?;
    record(tx, collection.id, uri, &existing.uid, true).await?;
    Ok(existing)
}
