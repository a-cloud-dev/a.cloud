use super::content::cursor;
use super::{
    Capabilities, CapabilityError, CapabilityResult, CollectionView, Held, Invocation, Key,
    MAX_ROWS, StoredObject, holder, numbers,
};
use crate::collections::{Kind, Role};

const ENTRIES: &str = include_str!("../../../sql/port/entries.sql");
const CATEGORIES: &str = include_str!("../../../sql/port/categories.sql");
const MAX_TEXT: usize = 100;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub text: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: Key,
    pub etag: String,
    pub title: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryPage {
    pub items: Vec<Entry>,
    pub total: u32,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    pub items: Vec<StoredObject>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fetched {
    pub items: Vec<StoredObject>,
    pub rest: Vec<Key>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurring {
    pub key: Key,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Span {
    pub objects: Vec<StoredObject>,
    pub occurrences: Vec<Occurring>,
    pub truncated: Vec<Key>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CollectionChanges {
    pub changed: Vec<StoredObject>,
    pub removed: Vec<String>,
    pub token: String,
    pub more: bool,
}

#[derive(sqlx::FromRow)]
struct EntryRow {
    total: i64,
    id: i64,
    collection_id: i64,
    uid: String,
    etag: String,
    title: String,
    sort: String,
}

pub(super) fn bad_token() -> CapabilityError {
    CapabilityError::Invalid("unknown token".into())
}

fn pattern(text: &str) -> CapabilityResult<String> {
    if text.len() > MAX_TEXT {
        return Err(CapabilityError::Limit("the text is too long".into()));
    }
    let escaped = text
        .to_lowercase()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Ok(format!("%{escaped}%"))
}

fn listed(all: &[Held]) -> (Vec<i64>, Vec<i64>) {
    let ids = all
        .iter()
        .filter(|held| held.sees_details())
        .map(|held| held.collection.id)
        .collect();
    let own = all
        .iter()
        .filter(|held| held.role == Role::Owner)
        .map(|held| held.collection.id)
        .collect();
    (ids, own)
}

impl Capabilities {
    pub async fn collections(
        &self,
        invocation: &Invocation,
        kind: Kind,
    ) -> CapabilityResult<Vec<CollectionView>> {
        let actor = self.require_user(invocation).await?;
        self.dav.collections.ensure_default(actor, kind).await?;
        let found = self.visible(actor, None, Some(kind)).await?;
        Ok(found.iter().map(Held::view).collect())
    }

    pub async fn entries(
        &self,
        invocation: &Invocation,
        collections: &[String],
        filter: &Filter,
        after: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<EntryPage> {
        let actor = self.require_user(invocation).await?;
        let all = self.held_all(actor, &numbers(collections)?).await?;
        let (ids, own) = listed(&all);
        let text = filter.text.as_deref().map(str::trim);
        let text = text.filter(|text| !text.is_empty()).map(pattern);
        let after = after
            .map(|after| after.split_once(':').ok_or_else(bad_token))
            .transpose()?;
        let (after_id, after_sort) = match after {
            Some((id, sort)) => (cursor(Some(id))?, Some(sort)),
            None => (0, None),
        };
        let limit = limit.clamp(1, MAX_ROWS * 4) as usize;
        let mut rows: Vec<EntryRow> = sqlx::query_as(ENTRIES)
            .bind(&ids)
            .bind(&own)
            .bind(text.transpose()?)
            .bind(&filter.category)
            .bind(after_sort)
            .bind(after_id)
            .bind(i64::try_from(limit + 1).unwrap_or(i64::MAX))
            .fetch_all(&self.db)
            .await?;
        let total = rows.first().map_or(0, |row| row.total);
        let has_more = rows.len() > limit;
        rows.truncate(limit);
        let next = rows
            .last()
            .filter(|_| has_more)
            .map(|row| format!("{}:{}", row.id, row.sort));
        let items = rows
            .into_iter()
            .map(|row| {
                Ok(Entry {
                    key: holder(&all, row.collection_id)?.key(row.uid),
                    etag: row.etag,
                    title: row.title,
                })
            })
            .collect::<CapabilityResult<_>>()?;
        Ok(EntryPage {
            items,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            next,
        })
    }

    pub async fn categories(
        &self,
        invocation: &Invocation,
        collections: &[String],
    ) -> CapabilityResult<Vec<(String, u32)>> {
        let actor = self.require_user(invocation).await?;
        let all = self.held_all(actor, &numbers(collections)?).await?;
        let (ids, own) = listed(&all);
        let rows: Vec<(String, i64)> = sqlx::query_as(CATEGORIES)
            .bind(&ids)
            .bind(&own)
            .fetch_all(&self.db)
            .await?;
        Ok(rows
            .into_iter()
            .map(|(name, count)| (name, u32::try_from(count).unwrap_or(u32::MAX)))
            .collect())
    }
}
