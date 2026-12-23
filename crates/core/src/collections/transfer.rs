use sqlx::{Postgres, Transaction};

use super::objects::{Object, Stored, record};
use super::prepared::{Prepared, prepare};
use super::{Collection, Collections, Kind, MAX_OBJECTS, validate_uri};
use crate::secret::{fresh_etag, unix_now};
use crate::{Error, Result};

const LOCK_PAIR: &str = include_str!("../../sql/collections/lock_pair.sql");
const OBJECT: &str = include_str!("../../sql/collections/object.sql");
const BY_UID: &str = include_str!("../../sql/collections/by_uid.sql");
const UPSERT: &str = include_str!("../../sql/collections/upsert.sql");
const REMOVE: &str = include_str!("../../sql/collections/delete_object.sql");
const OBJECT_COUNT: &str = include_str!("../../sql/collections/object_count.sql");

#[derive(Clone, Debug)]
pub struct Transfer<'a> {
    pub from: &'a str,
    pub object: &'a str,
    pub to: &'a str,
    pub new_object: &'a str,
    pub is_move: bool,
    pub is_overwrite: bool,
}

fn pick<'a>(pair: &'a [Collection], uri: &str) -> Result<&'a Collection> {
    pair.iter()
        .find(|found| found.uri == uri)
        .ok_or(Error::NotFound)
}

async fn fetch(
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

async fn check_target(
    tx: &mut Transaction<'_, Postgres>,
    source: &Collection,
    target: &Collection,
    plan: &Transfer<'_>,
    uid: &str,
    is_new: bool,
) -> Result<()> {
    let clash: Option<String> = sqlx::query_scalar(BY_UID)
        .bind(target.id)
        .bind(uid)
        .bind(plan.new_object)
        .fetch_optional(&mut **tx)
        .await?;
    if clash.is_some() && !(plan.is_move && source.id == target.id) {
        return Err(Error::AlreadyExists(uid.to_owned()));
    }
    if is_new {
        let count: i64 = sqlx::query_scalar(OBJECT_COUNT)
            .bind(target.id)
            .fetch_one(&mut **tx)
            .await?;
        if count >= MAX_OBJECTS {
            return Err(Error::QuotaExceeded);
        }
    }
    Ok(())
}

async fn write(
    tx: &mut Transaction<'_, Postgres>,
    target: &Collection,
    plan: &Transfer<'_>,
    original: &Object,
    prepared: &Prepared,
) -> Result<Object> {
    Ok(sqlx::query_as(UPSERT)
        .bind(target.id)
        .bind(plan.new_object)
        .bind(&prepared.uid)
        .bind(fresh_etag())
        .bind(&original.data)
        .bind(original.size)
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
        .await?)
}

impl Collections {
    async fn check_transfer(&self, user_id: i64, kind: Kind, plan: &Transfer<'_>) -> Result<()> {
        validate_uri(plan.new_object)?;
        self.ensure_if_default(user_id, kind, plan.from).await?;
        self.ensure_if_default(user_id, kind, plan.to).await?;
        if plan.from == plan.to && plan.object == plan.new_object {
            return Err(Error::invalid(
                "target",
                "the source and the target are the same",
            ));
        }
        Ok(())
    }

    pub async fn transfer(&self, user_id: i64, kind: Kind, plan: Transfer<'_>) -> Result<Stored> {
        self.check_transfer(user_id, kind, &plan).await?;
        let mut tx = self.pool().begin().await?;
        let names = vec![plan.from.to_owned(), plan.to.to_owned()];
        let pair: Vec<Collection> = sqlx::query_as(LOCK_PAIR)
            .bind(user_id)
            .bind(kind.as_str())
            .bind(&names)
            .fetch_all(&mut *tx)
            .await?;
        let (source, target) = (pick(&pair, plan.from)?, pick(&pair, plan.to)?);
        let original = fetch(&mut tx, source.id, plan.object)
            .await?
            .ok_or(Error::NotFound)?;
        let existing = fetch(&mut tx, target.id, plan.new_object).await?;
        if existing.is_some() && !plan.is_overwrite {
            return Err(Error::Changed);
        }
        let prepared = prepare(kind, &original.data)?;
        check_target(
            &mut tx,
            source,
            target,
            &plan,
            &prepared.uid,
            existing.is_none(),
        )
        .await?;
        if plan.is_move {
            sqlx::query(REMOVE)
                .bind(source.id)
                .bind(plan.object)
                .execute(&mut *tx)
                .await?;
            record(&mut tx, source.id, plan.object, &original.uid, true).await?;
        }
        let object = write(&mut tx, target, &plan, &original, &prepared).await?;
        record(&mut tx, target.id, plan.new_object, &prepared.uid, false).await?;
        tx.commit().await?;
        Ok(Stored {
            object,
            is_created: existing.is_none(),
        })
    }
}
