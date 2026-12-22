use calcard::common::timezone::Tz;
use calcard::icalendar::ICalendarComponentType;
use calcard::icalendar::dates::TimeOrDelta;

use super::model::Occurrence;
use super::read::{key_of, master, start_of};
use super::scope::is_recurring;
use super::time::{format_local, local_of};
use crate::Result;
use acloud_ical::Node;

pub const PER_EVENT_OCCURRENCES: usize = 1_000;
pub const EXPANSION_LIMIT: usize = 20_000;

pub struct Found {
    pub occurrences: Vec<Occurrence>,
    pub is_truncated: bool,
    pub expanded: usize,
}

pub fn occurrences(
    root: &Node,
    data: &str,
    event_id: &str,
    from: i64,
    to: i64,
    limit: usize,
) -> Result<Found> {
    let Some(calendar) = crate::collections::ical::expandable(data) else {
        return Ok(Found {
            occurrences: Vec::new(),
            is_truncated: false,
            expanded: 0,
        });
    };
    let expanded = calendar.expand_dates(Tz::UTC, limit);
    let head = master(root)?;
    let zone = start_of(head)?.zone_name();
    let children: Vec<&Node> = super::read::events(root).collect();
    let event_ids: Vec<usize> = calendar
        .components
        .iter()
        .enumerate()
        .filter(|(_, component)| component.component_type == ICalendarComponentType::VEvent)
        .map(|(index, _)| index)
        .collect();
    let recurring = is_recurring(head);
    let mut found = Vec::new();
    for event in &expanded.events {
        let start = event.start.timestamp();
        let end = match &event.end {
            TimeOrDelta::Time(time) => time.timestamp(),
            TimeOrDelta::Delta(delta) => start + delta.num_seconds(),
        };
        if !(start < to && (end > from || (end == start && start >= from))) {
            continue;
        }
        let node = usize::try_from(event.comp_id)
            .ok()
            .and_then(|index| event_ids.iter().position(|found| *found == index))
            .and_then(|position| children.get(position));
        let recurrence_id = node
            .and_then(|node| node.get("RECURRENCE-ID"))
            .and_then(|prop| super::time::When::parse(prop).ok())
            .map(|when| key_of(&when, zone.as_deref()))
            .or_else(|| recurring.then(|| format_local(local_of(zone.as_deref(), start))));
        found.push(Occurrence {
            event_id: event_id.to_owned(),
            recurrence_id,
            start_ms: start * 1000,
            end_ms: end * 1000,
        });
    }
    let is_cut = found.len() > PER_EVENT_OCCURRENCES;
    found.truncate(PER_EVENT_OCCURRENCES);
    Ok(Found {
        occurrences: found,
        is_truncated: is_cut || expanded.events.len() >= limit,
        expanded: expanded.events.len(),
    })
}
