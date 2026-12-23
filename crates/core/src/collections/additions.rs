use sqlx::{Postgres, Transaction};

use super::prepared::{Prepared, prepare};
use super::{Collection, Kind, MAX_OBJECTS};
use crate::secret::{fresh_etag, unix_now};
use crate::{Error, Result};

const ADD_MANY: &str = include_str!("../../sql/collections/add_many.sql");
const ANY_KNOWN: &str = include_str!("../../sql/collections/any_known.sql");
const OBJECT_COUNT: &str = include_str!("../../sql/collections/object_count.sql");

pub(crate) struct Addition {
    pub(crate) uid: String,
    pub(crate) uri: String,
    pub(crate) data: String,
}

pub(crate) async fn are_new(
    tx: &mut Transaction<'_, Postgres>,
    collection: &Collection,
    additions: &[Addition],
) -> Result<bool> {
    let uids: Vec<&str> = additions.iter().map(|one| one.uid.as_str()).collect();
    let uris: Vec<&str> = additions.iter().map(|one| one.uri.as_str()).collect();
    let is_known: bool = sqlx::query_scalar(ANY_KNOWN)
        .bind(collection.id)
        .bind(uids)
        .bind(uris)
        .fetch_one(&mut **tx)
        .await?;
    Ok(!is_known)
}

async fn check_room(
    tx: &mut Transaction<'_, Postgres>,
    collection: &Collection,
    wanted: usize,
) -> Result<()> {
    let count: i64 = sqlx::query_scalar(OBJECT_COUNT)
        .bind(collection.id)
        .fetch_one(&mut **tx)
        .await?;
    let wanted = i64::try_from(wanted).map_err(|_| Error::QuotaExceeded)?;
    if count + wanted > MAX_OBJECTS {
        return Err(Error::QuotaExceeded);
    }
    Ok(())
}

fn column<Value>(all: &[Prepared], pick: impl Fn(&Prepared) -> Value) -> Vec<Value> {
    all.iter().map(pick).collect()
}

pub(crate) async fn add_in(
    tx: &mut Transaction<'_, Postgres>,
    collection: &Collection,
    kind: Kind,
    additions: &[Addition],
) -> Result<Vec<String>> {
    check_room(tx, collection, additions.len()).await?;
    let all = additions
        .iter()
        .map(|one| prepare(kind, &one.data))
        .collect::<Result<Vec<_>>>()?;
    let etags: Vec<String> = additions.iter().map(|_| fresh_etag()).collect();
    let uris: Vec<&str> = additions.iter().map(|one| one.uri.as_str()).collect();
    let data: Vec<&str> = additions.iter().map(|one| one.data.as_str()).collect();
    sqlx::query(ADD_MANY)
        .bind(collection.id)
        .bind(uris)
        .bind(column(&all, |one| one.uid.clone()))
        .bind(&etags)
        .bind(data)
        .bind(column(&all, |one| one.component.clone()))
        .bind(column(&all, |one| one.first_start))
        .bind(column(&all, |one| one.last_end))
        .bind(column(&all, |one| one.is_recurring))
        .bind(column(&all, |one| one.search_text.clone()))
        .bind(column(&all, |one| one.class.clone()))
        .bind(column(&all, |one| one.title.clone()))
        .bind(column(&all, |one| {
            serde_json::json!(one.categories).to_string()
        }))
        .bind(unix_now())
        .execute(&mut **tx)
        .await?;
    Ok(etags)
}
