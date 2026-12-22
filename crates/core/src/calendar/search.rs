use super::mask::{Visibility, visibility};
use super::model::{EventView, Occurrence};
use super::range;
use super::read::{master, view};
use super::scope::is_recurring;
use super::service::Calendars;
use crate::collections::Kind;
use crate::{Error, Result};

pub const MAX_SEARCH_HITS: usize = 50;
const MAX_TERM: usize = 200;
const MAX_CANDIDATES: usize = 2_000;
const WINDOW_SECONDS: i64 = 400 * 86_400;
const WIDE_LIMIT: usize = 2_000;
const FOREVER: i64 = i64::MAX / 4;

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub event: EventView,
    pub occurrence: Occurrence,
    pub is_past: bool,
}

fn matches(event: &EventView, term: &str) -> bool {
    let fields = &event.fields;
    let people = fields
        .participants
        .iter()
        .flat_map(|(key, who)| [key.as_str(), who.name.as_str(), who.email.as_str()]);
    [
        fields.title.as_str(),
        fields.location.as_str(),
        fields.description.as_str(),
    ]
    .into_iter()
    .chain(people)
    .any(|text| text.to_lowercase().contains(term))
}

fn distance(occurrence: &Occurrence, now_ms: i64) -> i64 {
    if occurrence.start_ms > now_ms {
        occurrence.start_ms - now_ms
    } else if occurrence.end_ms > now_ms {
        0
    } else {
        now_ms - occurrence.end_ms
    }
}

fn nearest(
    root: &acloud_ical::Node,
    data: &str,
    event_id: &str,
    now: i64,
) -> Result<Option<Occurrence>> {
    let recurring = is_recurring(master(root)?);
    let near = if recurring {
        range::occurrences(
            root,
            data,
            event_id,
            now - WINDOW_SECONDS,
            now + WINDOW_SECONDS,
            WIDE_LIMIT,
        )?
        .occurrences
    } else {
        Vec::new()
    };
    let found = if near.is_empty() {
        range::occurrences(root, data, event_id, -FOREVER, FOREVER, WIDE_LIMIT)?.occurrences
    } else {
        near
    };
    let now_ms = now * 1000;
    Ok(found
        .into_iter()
        .min_by_key(|occurrence| (distance(occurrence, now_ms), occurrence.start_ms)))
}

impl Calendars {
    pub async fn search(
        &self,
        user: i64,
        query: &str,
        limit: usize,
        now: i64,
    ) -> Result<Vec<SearchHit>> {
        let term = query.trim().to_lowercase();
        if term.is_empty() {
            return Ok(Vec::new());
        }
        if term.chars().count() > MAX_TERM {
            return Err(Error::invalid("q", "use at most 200 characters"));
        }
        let mut hits: Vec<SearchHit> = Vec::new();
        let mut budget = MAX_CANDIDATES;
        for entry in self.calendars(user).await? {
            let rows = self
                .collections
                .text_search(
                    entry.collection.owner_id,
                    Kind::Calendar,
                    &entry.collection.uri,
                    "VEVENT",
                    &term,
                )
                .await?;
            for object in rows {
                if budget == 0 {
                    break;
                }
                budget -= 1;
                if visibility(entry.role, &object.class) != Visibility::Full {
                    continue;
                }
                let Ok(root) = acloud_ical::parse(&object.data) else {
                    continue;
                };
                let Ok(event) = view(&root, &entry.home_uri) else {
                    continue;
                };
                if !matches(&event, &term) {
                    continue;
                }
                if let Some(occurrence) = nearest(&root, &object.data, &event.id, now)? {
                    let is_past = occurrence.end_ms <= now * 1000;
                    hits.push(SearchHit {
                        event,
                        occurrence,
                        is_past,
                    });
                }
            }
        }
        let now_ms = now * 1000;
        hits.sort_by_key(|hit| (distance(&hit.occurrence, now_ms), hit.event.id.clone()));
        hits.truncate(limit.clamp(1, MAX_SEARCH_HITS));
        Ok(hits)
    }
}
