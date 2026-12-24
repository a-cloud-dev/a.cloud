use super::read::{Fetched, Page, bad_token};
use super::{
    Capabilities, CapabilityError, CapabilityResult, Held, Invocation, Key, MAX_PAGE_BYTES,
    MAX_ROWS, holder, number,
};
use crate::collections::Object;

const PAGE: &str = include_str!("../../../sql/port/page.sql");
const BY_KEYS: &str = include_str!("../../../sql/port/by_keys.sql");
const MAX_KEYS: usize = 200;

#[derive(sqlx::FromRow)]
struct PageRow {
    #[sqlx(flatten)]
    object: Object,
    found: i64,
}

pub(super) fn cursor(text: Option<&str>) -> CapabilityResult<i64> {
    text.map_or(Ok(0), |text| text.parse().map_err(|_| bad_token()))
}

impl Capabilities {
    pub(super) async fn page_of(
        &self,
        held: &Held,
        after: i64,
        limit: u32,
    ) -> CapabilityResult<(Vec<Object>, Option<i64>)> {
        let limit = limit.clamp(1, MAX_ROWS);
        let rows: Vec<PageRow> = sqlx::query_as(PAGE)
            .bind(held.collection.id)
            .bind(after)
            .bind(i64::from(limit) + 1)
            .bind(MAX_PAGE_BYTES)
            .fetch_all(&self.db)
            .await?;
        let found = rows.first().map_or(0, |row| row.found);
        let objects: Vec<Object> = rows
            .into_iter()
            .take(limit as usize)
            .map(|row| row.object)
            .collect();
        let has_more = i64::try_from(objects.len()).unwrap_or(i64::MAX) < found;
        let next = objects.last().filter(|_| has_more).map(|object| object.id);
        Ok((objects, next))
    }

    pub async fn objects(
        &self,
        invocation: &Invocation,
        collection: &str,
        after: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<Page> {
        let actor = self.require_user(invocation).await?;
        let held = self.held_one(actor, collection).await?;
        let (objects, next) = self.page_of(&held, cursor(after)?, limit).await?;
        Ok(Page {
            items: objects
                .into_iter()
                .filter_map(|object| held.shape(object))
                .collect(),
            next: next.map(|id| id.to_string()),
        })
    }

    pub async fn fetched(
        &self,
        invocation: &Invocation,
        keys: &[Key],
    ) -> CapabilityResult<Fetched> {
        let actor = self.require_user(invocation).await?;
        if keys.len() > MAX_KEYS {
            return Err(CapabilityError::Limit("at most 200 objects".into()));
        }
        let ids = keys
            .iter()
            .map(|key| number(&key.collection))
            .collect::<CapabilityResult<Vec<_>>>()?;
        let mut wanted = ids.clone();
        wanted.sort_unstable();
        wanted.dedup();
        let all = self.held_all(actor, &wanted).await?;
        let uids: Vec<&str> = keys.iter().map(|key| key.uid.as_str()).collect();
        let rows: Vec<Object> = sqlx::query_as(BY_KEYS)
            .bind(&ids)
            .bind(&uids)
            .fetch_all(&self.db)
            .await?;
        let mut answer = Fetched::default();
        let mut bytes = 0;
        for object in rows {
            let Some(shaped) = holder(&all, object.collection_id)?.shape(object) else {
                continue;
            };
            bytes += shaped.data.len();
            if bytes > MAX_PAGE_BYTES as usize && !answer.items.is_empty() {
                answer.rest.push(shaped.key);
            } else {
                answer.items.push(shaped);
            }
        }
        Ok(answer)
    }
}
