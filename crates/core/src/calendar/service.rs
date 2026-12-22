use chrono::NaiveDateTime;

use acloud_ical::Node;

use super::model::{EventPatch, EventView, Occurrence, RecurrenceRule, Scope};

use super::read::view;

use super::range;

use super::mask::{Visibility, mask, mask_text, visibility};
use crate::collections::{
    Action, Batch, Collection, Collections, Done, Kind, Object, Op, Role, Target, home_uri,
};

use crate::files::Condition;

use crate::notifications::Notifications;

use crate::secret::unix_now;

use crate::{Error, Result};

pub const MAX_RANGE_SECONDS: i64 = 427 * 86_400;
pub const MAX_ANSWER_OCCURRENCES: usize = 20_000;

const MAX_ANSWER_EVENTS: usize = 5_000;

#[derive(Clone)]
pub struct Calendars {
    pub(super) collections: Collections,
    pub(super) notifications: Notifications,
}

#[derive(Clone, Debug)]
pub struct Range {
    pub events: Vec<EventView>,
    pub occurrences: Vec<Occurrence>,
    pub is_truncated: bool,
    pub truncated_events: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Changed {
    pub change_id: String,
    pub changes: Vec<Change>,
    pub not_notified: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Change {
    pub id: String,
    pub after: Option<EventView>,
}

pub struct Update<'a> {
    pub scope: Scope,
    pub recurrence_id: Option<&'a str>,
    pub patch: &'a EventPatch,
    pub rules: Option<&'a [RecurrenceRule]>,
    pub move_to: Option<&'a str>,
    pub expected_sequence: i64,
}

pub(super) fn now() -> NaiveDateTime {
    chrono::DateTime::from_timestamp(unix_now(), 0)
        .unwrap_or_default()
        .naive_utc()
}

pub(super) fn put_op(calendar: &str, uri: &str, data: String, condition: Condition) -> Op {
    Op {
        calendar: calendar.to_owned(),
        uri: uri.to_owned(),
        action: Action::Put { data, condition },
    }
}

pub(super) fn calendar_id(uri: &str, owner_name: Option<&str>) -> String {
    owner_name.map_or_else(|| uri.to_owned(), |name| home_uri(uri, name))
}

fn change_of(done: &Done, owner_name: Option<&str>) -> Result<Change> {
    let calendar = calendar_id(&done.calendar, owner_name);
    match &done.after {
        Some(object) => {
            let event = view(&acloud_ical::parse(&object.data)?, &calendar)?;
            Ok(Change {
                id: event.id.clone(),
                after: Some(event),
            })
        }
        None => {
            let root = acloud_ical::parse(done.before.as_deref().unwrap_or_default())?;
            let event = view(&root, &calendar)?;
            Ok(Change {
                id: event.id,
                after: None,
            })
        }
    }
}

pub(super) fn changed(batch: Batch, owner_name: Option<&str>) -> Result<Changed> {
    let mut changes: Vec<Change> = Vec::new();
    for done in &batch.done {
        let change = change_of(done, owner_name)?;
        match changes.iter_mut().find(|found| found.id == change.id) {
            Some(existing) => *existing = change,
            None => changes.push(change),
        }
    }
    Ok(Changed {
        change_id: batch.token,
        changes,
        not_notified: Vec::new(),
    })
}

#[derive(Clone, Debug)]
pub struct CalendarEntry {
    pub collection: Collection,
    pub home_uri: String,
    pub role: Role,
    pub owner_name: Option<String>,
    pub owner_display_name: Option<String>,
    pub subscription: Option<super::subscriptions::Subscription>,
}

impl Calendars {
    pub const fn new(collections: Collections, notifications: Notifications) -> Self {
        Self {
            collections,
            notifications,
        }
    }

    pub(super) async fn load(
        &self,
        target: &Target,
        uid: &str,
        writing: bool,
    ) -> Result<(Object, Node)> {
        let object = self
            .collections
            .object_by_uid(target.owner, Kind::Calendar, &target.uri, uid)
            .await?;
        let root = acloud_ical::parse(&object.data)?;
        match visibility(target.role, &object.class) {
            Visibility::Hidden => Err(Error::NotFound),
            Visibility::Masked if writing => Err(Error::Forbidden),
            Visibility::Masked => Ok((object, mask(&root))),
            Visibility::Full => Ok((object, root)),
        }
    }

    pub async fn calendars(&self, user: i64) -> Result<Vec<CalendarEntry>> {
        let mut entries: Vec<CalendarEntry> = self
            .collections
            .list(user, Kind::Calendar)
            .await?
            .into_iter()
            .map(|collection| CalendarEntry {
                home_uri: collection.uri.clone(),
                collection,
                role: Role::Owner,
                owner_name: None,
                owner_display_name: None,
                subscription: None,
            })
            .collect();
        for shared in self.collections.shared_with(user, Kind::Calendar).await? {
            entries.push(CalendarEntry {
                collection: shared.collection,
                home_uri: shared.home_uri,
                role: shared.role,
                owner_name: Some(shared.owner_username),
                owner_display_name: Some(shared.owner_display_name),
                subscription: None,
            });
        }
        let ids: Vec<i64> = entries.iter().map(|entry| entry.collection.id).collect();
        let mut subscriptions = self.subscriptions_of(&ids).await?;
        for entry in &mut entries {
            entry.subscription = subscriptions.remove(&entry.collection.id);
        }
        Ok(entries)
    }

    fn collect_object(
        &self,
        answer: &mut Range,
        budget: &mut usize,
        calendar: &str,
        object: &Object,
        span: (i64, i64),
    ) -> Result<bool> {
        let is_full = answer.occurrences.len() >= MAX_ANSWER_OCCURRENCES
            || answer.events.len() >= MAX_ANSWER_EVENTS
            || *budget == 0;
        if is_full {
            answer.is_truncated = true;
            return Ok(false);
        }
        let Ok(root) = acloud_ical::parse(&object.data) else {
            return Ok(true);
        };
        let Ok(event) = view(&root, calendar) else {
            return Ok(true);
        };
        let limit = range::EXPANSION_LIMIT.min(*budget);
        let found = range::occurrences(&root, &object.data, &event.id, span.0, span.1, limit)?;
        *budget = budget.saturating_sub(found.expanded.max(1));
        if found.is_truncated {
            answer.truncated_events.push(event.id.clone());
        }
        if found.occurrences.is_empty() && !found.is_truncated {
            return Ok(true);
        }
        let room = MAX_ANSWER_OCCURRENCES.saturating_sub(answer.occurrences.len());
        if found.occurrences.len() > room {
            answer.is_truncated = true;
        }
        answer
            .occurrences
            .extend(found.occurrences.into_iter().take(room));
        answer.events.push(event);
        Ok(true)
    }

    pub async fn range(
        &self,
        user: i64,
        from_ms: i64,
        to_ms: i64,
        only: Option<&[String]>,
    ) -> Result<Range> {
        let (from, to) = (from_ms.div_euclid(1000), to_ms.div_euclid(1000));
        if from >= to || to - from > MAX_RANGE_SECONDS {
            return Err(Error::invalid(
                "range",
                "ask for at most 14 months at a time",
            ));
        }
        let all = self.calendars(user).await?;
        let mut answer = Range {
            events: Vec::new(),
            occurrences: Vec::new(),
            is_truncated: false,
            truncated_events: Vec::new(),
        };
        let mut budget = crate::collections::ical::QUERY_BUDGET;
        for entry in all
            .iter()
            .filter(|found| only.is_none_or(|wanted| wanted.contains(&found.home_uri)))
        {
            let owner = entry.collection.owner_id;
            let rows = self
                .collections
                .in_range(
                    owner,
                    &entry.collection.uri,
                    Some("VEVENT"),
                    Some((from, to)),
                )
                .await?;
            answer.is_truncated |=
                i64::try_from(rows.len()).unwrap_or(i64::MAX) >= crate::collections::MAX_QUERY_ROWS;
            for mut object in rows {
                match visibility(entry.role, &object.class) {
                    Visibility::Hidden => continue,
                    Visibility::Masked => match mask_text(&object.data) {
                        Ok(text) => object.data = text,
                        Err(_) => continue,
                    },
                    Visibility::Full => {}
                }
                if !self.collect_object(
                    &mut answer,
                    &mut budget,
                    &entry.home_uri,
                    &object,
                    (from, to),
                )? {
                    break;
                }
            }
        }
        Ok(answer)
    }

    pub async fn event(&self, user: i64, calendar: &str, uid: &str) -> Result<EventView> {
        let target = self.target(user, calendar).await?;
        let (_, root) = self.load(&target, uid, false).await?;
        view(&root, calendar)
    }
}
