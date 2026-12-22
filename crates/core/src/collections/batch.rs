use sqlx::{Postgres, Transaction};

use super::objects::{Object, record};
use super::prepared::prepare;
use super::{Collection, Collections, Kind, MAX_OBJECTS};
use crate::files::Condition;
use crate::secret::{fresh_etag, unix_now};
use crate::{Error, Result};

const LOCK_ALL: &str = include_str!("../../sql/collections/lock_pair.sql");
const OBJECT: &str = include_str!("../../sql/collections/object.sql");
const BY_UID: &str = include_str!("../../sql/collections/by_uid.sql");
const UPSERT: &str = include_str!("../../sql/collections/upsert.sql");
const REMOVE: &str = include_str!("../../sql/collections/delete_object.sql");
const OBJECT_COUNT: &str = include_str!("../../sql/collections/object_count.sql");

#[derive(Clone, Debug)]
pub enum Action {
    Put { data: String, condition: Condition },
    Remove { if_match: Option<String> },
}

#[derive(Clone, Debug)]
pub struct Op {
    pub calendar: String,
    pub uri: String,
    pub action: Action,
}

#[derive(Clone, Debug)]
pub struct Done {
    pub calendar: String,
    pub uri: String,
    pub before: Option<String>,
    pub after: Option<Object>,
}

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
    kind: Kind,
    uri: &str,
    data: &str,
    condition: &Condition,
) -> Result<(Option<Object>, Object)> {
    super::validate_uri(uri)?;
    let prepared = prepare(kind, data)?;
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
        .bind(&prepared.component)
        .bind(prepared.first_start)
        .bind(prepared.last_end)
        .bind(prepared.is_recurring)
        .bind(&prepared.search_text)
        .bind(unix_now())
        .bind(&prepared.class)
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

async fn lock_all(
    tx: &mut Transaction<'_, Postgres>,
    user: i64,
    kind: Kind,
    uris: &[String],
) -> Result<Vec<Collection>> {
    let found: Vec<Collection> = sqlx::query_as(LOCK_ALL)
        .bind(user)
        .bind(kind.as_str())
        .bind(uris)
        .fetch_all(&mut **tx)
        .await?;
    let missing = uris
        .iter()
        .any(|uri| !found.iter().any(|collection| &collection.uri == uri));
    if missing {
        Err(Error::NotFound)
    } else {
        Ok(found)
    }
}

fn collection_of<'a>(all: &'a [Collection], uri: &str) -> Result<&'a Collection> {
    all.iter()
        .find(|collection| collection.uri == uri)
        .ok_or(Error::NotFound)
}

async fn run(
    tx: &mut Transaction<'_, Postgres>,
    kind: Kind,
    all: &[Collection],
    ops: &[Op],
) -> Result<Vec<Done>> {
    let mut done = Vec::with_capacity(ops.len());
    for op in ops {
        let collection = collection_of(all, &op.calendar)?;
        let entry = match &op.action {
            Action::Put { data, condition } => {
                let (before, after) =
                    write_in(tx, collection, kind, &op.uri, data, condition).await?;
                Done {
                    calendar: op.calendar.clone(),
                    uri: op.uri.clone(),
                    before: before.map(|object| object.data),
                    after: Some(after),
                }
            }
            Action::Remove { if_match } => {
                let before = remove_in(tx, collection, &op.uri, if_match.as_deref()).await?;
                Done {
                    calendar: op.calendar.clone(),
                    uri: op.uri.clone(),
                    before: Some(before.data),
                    after: None,
                }
            }
        };
        done.push(entry);
    }
    Ok(done)
}

impl Collections {
    pub async fn deliver(&self, owner: i64, kind: Kind, ops: &[Op]) -> Result<Vec<Done>> {
        let mut names: Vec<String> = ops.iter().map(|op| op.calendar.clone()).collect();
        names.sort();
        names.dedup();
        for name in &names {
            self.ensure_if_default(owner, kind, name).await?;
        }
        let mut tx = self.pool().begin().await?;
        let all = lock_all(&mut tx, owner, kind, &names).await?;
        let done = run(&mut tx, kind, &all, ops).await?;
        tx.commit().await?;
        Ok(done)
    }
}
