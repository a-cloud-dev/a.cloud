use super::range;
use super::read::master;
use super::schedule::{key_of as address_key, keys_of_user as address_keys};
use super::service::{Calendars, MAX_RANGE_SECONDS};
use crate::{Error, Result};
use acloud_ical::Node;

const MAX_PEOPLE: usize = 50;
const EXPANSION: usize = 5_000;
const MAX_INTERVALS: usize = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BusyStatus {
    Busy,
    Tentative,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start_ms: i64,
    pub end_ms: i64,
    pub status: BusyStatus,
}

#[derive(Clone, Debug)]
pub struct PersonBusy {
    pub user_id: i64,
    pub name: String,
    pub is_visible: bool,
    pub intervals: Vec<Interval>,
}

fn status_of(head: &Node, keys: &[String]) -> Option<BusyStatus> {
    if head
        .get("TRANSP")
        .is_some_and(|prop| prop.value.eq_ignore_ascii_case("TRANSPARENT"))
    {
        return None;
    }
    let state = head
        .get("STATUS")
        .map(|prop| prop.value.to_ascii_uppercase());
    if state.as_deref() == Some("CANCELLED") {
        return None;
    }
    let own = head
        .all("ATTENDEE")
        .find(|prop| address_key(&prop.value).is_some_and(|key| keys.contains(&key)));
    match own
        .map(|prop| {
            prop.param("PARTSTAT")
                .unwrap_or("NEEDS-ACTION")
                .to_ascii_uppercase()
        })
        .as_deref()
    {
        Some("DECLINED") => None,
        Some("TENTATIVE" | "NEEDS-ACTION") => Some(BusyStatus::Tentative),
        _ if state.as_deref() == Some("TENTATIVE") => Some(BusyStatus::Tentative),
        _ => Some(BusyStatus::Busy),
    }
}

fn merged(mut intervals: Vec<Interval>) -> Vec<Interval> {
    intervals.sort_by_key(|interval| (interval.start_ms, interval.end_ms));
    let mut out: Vec<Interval> = Vec::new();
    for next in intervals {
        match out.last_mut() {
            Some(last) if next.start_ms <= last.end_ms && next.status == last.status => {
                last.end_ms = last.end_ms.max(next.end_ms)
            }
            _ => out.push(next),
        }
    }
    out
}

impl Calendars {
    pub async fn busy(
        &self,
        user: i64,
        people: &[i64],
        from_ms: i64,
        to_ms: i64,
    ) -> Result<Vec<PersonBusy>> {
        let (from, to) = (from_ms.div_euclid(1000), to_ms.div_euclid(1000));
        if from >= to || to - from > MAX_RANGE_SECONDS || people.len() > MAX_PEOPLE {
            return Err(Error::invalid(
                "range",
                "ask for at most 14 months and 50 people at a time",
            ));
        }
        let mut answer = Vec::with_capacity(people.len());
        for person in people {
            answer.push(self.busy_of(user, *person, from, to).await?);
        }
        Ok(answer)
    }

    async fn busy_of(&self, user: i64, person: i64, from: i64, to: i64) -> Result<PersonBusy> {
        let who = self.user_by_id(person).await?;
        let mut result = PersonBusy {
            user_id: person,
            name: who.display_name.clone(),
            is_visible: false,
            intervals: Vec::new(),
        };
        if who.is_disabled {
            return Ok(result);
        }
        let keys = address_keys(&who);
        let mut intervals = Vec::new();
        for collection in self
            .collections
            .list(person, crate::collections::Kind::Calendar)
            .await?
        {
            let Some(_) = self.collections.role_of(user, &collection).await? else {
                continue;
            };
            result.is_visible = true;
            let rows = self
                .collections
                .in_range(person, &collection.uri, Some("VEVENT"), Some((from, to)))
                .await?;
            for object in rows {
                let Ok(root) = acloud_ical::parse(&object.data) else {
                    continue;
                };
                let Some(status) = master(&root).ok().and_then(|head| status_of(head, &keys))
                else {
                    continue;
                };
                let found = range::occurrences(&root, &object.data, "busy", from, to, EXPANSION)?;
                intervals.extend(found.occurrences.into_iter().map(|occurrence| Interval {
                    start_ms: occurrence.start_ms,
                    end_ms: occurrence.end_ms.max(occurrence.start_ms + 1),
                    status,
                }));
            }
        }
        let mut merged = merged(intervals);
        merged.truncate(MAX_INTERVALS);
        result.intervals = merged;
        Ok(result)
    }
}
