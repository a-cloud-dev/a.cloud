use super::read::{Fetched, Occurring, Page, Span, bad_token};
use super::{
    Capabilities, CapabilityError, CapabilityResult, Held, Invocation, Key, MAX_PAGE_BYTES,
    MAX_ROWS, holder, number, numbers,
};
use crate::calendar::range;
use crate::collections::Object;

const PAGE: &str = include_str!("../../../sql/port/page.sql");
const BY_KEYS: &str = include_str!("../../../sql/port/by_keys.sql");
const MAX_KEYS: usize = 200;
const MAX_WINDOW: i64 = 427 * 86_400;

#[derive(sqlx::FromRow)]
struct PageRow {
    #[sqlx(flatten)]
    object: Object,
    found: i64,
}

pub(super) struct Window {
    pub(super) ids: Vec<i64>,
    pub(super) after: i64,
    pub(super) range: Option<(i64, i64)>,
    pub(super) limit: u32,
}

pub(super) fn cursor(text: Option<&str>) -> CapabilityResult<i64> {
    text.map_or(Ok(0), |text| text.parse().map_err(|_| bad_token()))
}

impl Capabilities {
    pub(super) async fn page_of(
        &self,
        window: Window,
    ) -> CapabilityResult<(Vec<Object>, Option<i64>)> {
        let limit = window.limit.clamp(1, MAX_ROWS);
        let rows: Vec<PageRow> = sqlx::query_as(PAGE)
            .bind(window.ids)
            .bind(window.after)
            .bind(window.range.map(|(start, _)| start))
            .bind(window.range.map(|(_, end)| end))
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
        let window = Window {
            ids: vec![held.collection.id],
            after: cursor(after)?,
            range: None,
            limit,
        };
        let (objects, next) = self.page_of(window).await?;
        let mut items = Vec::with_capacity(objects.len());
        for object in objects {
            items.extend(held.shape(object)?);
        }
        Ok(Page {
            items,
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
            let Some(shaped) = holder(&all, object.collection_id)?.shape(object)? else {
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

    pub async fn between(
        &self,
        invocation: &Invocation,
        collections: &[String],
        (start, end): (i64, i64),
        after: Option<&str>,
    ) -> CapabilityResult<Span> {
        let actor = self.require_user(invocation).await?;
        let is_short_enough = end
            .checked_sub(start)
            .is_some_and(|length| length <= MAX_WINDOW);
        if start >= end || !is_short_enough {
            return Err(CapabilityError::Invalid(
                "ask for at most 14 months at a time".into(),
            ));
        }
        let ids = numbers(collections)?;
        let all = self.held_all(actor, &ids).await?;
        let window = Window {
            ids,
            after: cursor(after)?,
            range: Some((start, end)),
            limit: MAX_ROWS,
        };
        let (objects, next) = self.page_of(window).await?;
        let mut span = Span {
            next: next.map(|id| id.to_string()),
            ..Span::default()
        };
        for object in objects {
            expand(
                holder(&all, object.collection_id)?,
                object,
                (start, end),
                &mut span,
            )?;
        }
        Ok(span)
    }
}

fn expand(
    held: &Held,
    object: Object,
    window: (i64, i64),
    span: &mut Span,
) -> CapabilityResult<()> {
    let found = range::occurrences(&object.data, window.0, window.1);
    if found.is_empty() {
        return Ok(());
    }
    let key = held.key(object.uid.clone());
    let Some(shaped) = held.shape(object)? else {
        return Ok(());
    };
    if found.len() >= range::MAX_OCCURRENCES {
        span.truncated.push(key.clone());
    }
    span.occurrences
        .extend(found.into_iter().map(|instance| Occurring {
            key: key.clone(),
            start: instance.start,
            end: instance.end,
        }));
    span.objects.push(shaped);
    Ok(())
}
