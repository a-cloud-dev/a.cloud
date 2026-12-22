use std::collections::BTreeSet;

use calcard::common::timezone::Tz;
use calcard::icalendar::dates::TimeOrDelta;
use calcard::icalendar::{ICalendar, ICalendarComponentType, ICalendarProperty};

use crate::{Error, Result};

pub const INDEX_LIMIT: usize = 2048;
pub const QUERY_BUDGET: usize = 200_000;
pub const PER_OBJECT_LIMIT: usize = 20_000;
const MAX_SEARCH_TEXT: usize = 1024;
pub(crate) const MAX_TITLE: usize = 200;
pub(crate) const MAX_CATEGORIES: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extracted {
    pub uid: String,
    pub component: String,
    pub first_start: Option<i64>,
    pub last_end: Option<i64>,
    pub is_recurring: bool,
    pub class: String,
    pub search_text: String,
    pub title: String,
    pub categories: Vec<String>,
}

fn invalid(reason: &str) -> Error {
    Error::invalid("calendar-data", reason)
}

fn main_component_name(kind: &ICalendarComponentType) -> Option<&'static str> {
    match kind {
        ICalendarComponentType::VEvent => Some("VEVENT"),
        ICalendarComponentType::VTodo => Some("VTODO"),
        ICalendarComponentType::VJournal => Some("VJOURNAL"),
        _ => None,
    }
}

pub(crate) fn expandable(data: &str) -> Option<ICalendar> {
    let mut calendar = ICalendar::parse(data).ok()?;
    for component in &mut calendar.components {
        component
            .entries
            .retain(|entry| entry.name != ICalendarProperty::Sequence);
    }
    Some(calendar)
}

fn parse(data: &str) -> Result<ICalendar> {
    expandable(data).ok_or_else(|| invalid("not a valid iCalendar object"))
}

fn identity(calendar: &ICalendar) -> Result<(String, &'static str)> {
    let mains: Vec<_> = calendar
        .components
        .iter()
        .filter_map(|component| {
            main_component_name(&component.component_type).map(|name| (component, name))
        })
        .collect();
    let Some((first, name)) = mains.first() else {
        return Err(invalid("the object has no event, task or journal"));
    };
    let uid = first
        .uid()
        .filter(|uid| !uid.is_empty())
        .ok_or_else(|| invalid("the object has no UID"))?;
    let same = mains
        .iter()
        .all(|(component, kind)| kind == name && component.uid() == Some(uid));
    if !same {
        return Err(invalid("all components must share one type and one UID"));
    }
    Ok((uid.to_owned(), name))
}

fn class_of(calendar: &ICalendar) -> String {
    let value = calendar
        .components
        .iter()
        .filter(|component| main_component_name(&component.component_type).is_some())
        .flat_map(|component| component.entries.iter())
        .find(|entry| entry.name == ICalendarProperty::Class)
        .and_then(|entry| entry.values.first())
        .and_then(|value| value.as_text())
        .map(str::to_ascii_uppercase);
    match value.as_deref() {
        Some("PRIVATE") => "PRIVATE".to_owned(),
        Some("CONFIDENTIAL") => "CONFIDENTIAL".to_owned(),
        _ => "PUBLIC".to_owned(),
    }
}

fn is_recurring(calendar: &ICalendar) -> bool {
    calendar.components.iter().any(|component| {
        component.entries.iter().any(|entry| {
            matches!(
                entry.name,
                ICalendarProperty::Rrule | ICalendarProperty::Rdate
            )
        })
    })
}

fn search_text(calendar: &ICalendar) -> String {
    let mut text = String::new();
    for component in &calendar.components {
        for entry in &component.entries {
            let wanted = matches!(
                entry.name,
                ICalendarProperty::Summary
                    | ICalendarProperty::Location
                    | ICalendarProperty::Description
            );
            for value in entry.values.iter().filter(|_| wanted) {
                if let Some(part) = value.as_text() {
                    text.push_str(part);
                    text.push(' ');
                }
            }
        }
    }
    text.to_lowercase().chars().take(MAX_SEARCH_TEXT).collect()
}

fn title(calendar: &ICalendar) -> String {
    let mains = || {
        calendar
            .components
            .iter()
            .filter(|component| main_component_name(&component.component_type).is_some())
    };
    mains()
        .find(|component| {
            !component
                .entries
                .iter()
                .any(|entry| entry.name == ICalendarProperty::RecurrenceId)
        })
        .or_else(|| mains().next())
        .into_iter()
        .flat_map(|component| component.entries.iter())
        .find(|entry| entry.name == ICalendarProperty::Summary)
        .and_then(|entry| entry.values.first())
        .and_then(|value| value.as_text())
        .map(|text| text.chars().take(MAX_TITLE).collect())
        .unwrap_or_default()
}

fn categories(calendar: &ICalendar) -> Vec<String> {
    let found: BTreeSet<String> = calendar
        .components
        .iter()
        .flat_map(|component| component.entries.iter())
        .filter(|entry| entry.name == ICalendarProperty::Categories)
        .flat_map(|entry| entry.values.iter())
        .filter_map(|value| value.as_text())
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .collect();
    found.into_iter().take(MAX_CATEGORIES).collect()
}

fn span(calendar: &ICalendar, limit: usize) -> Result<(Option<i64>, Option<i64>, bool)> {
    let expanded = calendar.expand_dates(Tz::UTC, limit);
    if !expanded.errors.is_empty() {
        return Err(invalid("a recurrence rule or a date is invalid"));
    }
    let mut first: Option<i64> = None;
    let mut last: Option<i64> = None;
    for event in &expanded.events {
        let start = event.start.timestamp();
        let end = match &event.end {
            TimeOrDelta::Time(time) => time.timestamp(),
            TimeOrDelta::Delta(delta) => start + delta.num_seconds(),
        };
        first = Some(first.map_or(start, |current| current.min(start)));
        last = Some(last.map_or(end, |current| current.max(end)));
    }
    Ok((first, last, expanded.events.len() >= limit))
}

pub fn extract(data: &str) -> Result<Extracted> {
    let calendar = parse(data)?;
    let (uid, component) = identity(&calendar)?;
    let (first_start, last_end, truncated) = span(&calendar, INDEX_LIMIT)?;
    let recurring = is_recurring(&calendar);
    Ok(Extracted {
        uid,
        component: component.to_owned(),
        first_start,
        last_end: if recurring && truncated {
            None
        } else {
            last_end
        },
        is_recurring: recurring,
        class: class_of(&calendar),
        search_text: search_text(&calendar),
        title: title(&calendar),
        categories: categories(&calendar),
    })
}

pub fn occurs_between(data: &str, start: i64, end: i64, budget: &mut usize) -> bool {
    let Some(calendar) = expandable(data) else {
        return false;
    };
    let limit = (*budget).clamp(1, PER_OBJECT_LIMIT);
    let expanded = calendar.expand_dates(Tz::UTC, limit);
    *budget = budget.saturating_sub(expanded.events.len());
    let spans: Vec<(i64, i64)> = expanded
        .events
        .iter()
        .map(|event| {
            let from = event.start.timestamp();
            let until = match &event.end {
                TimeOrDelta::Time(time) => time.timestamp(),
                TimeOrDelta::Delta(delta) => from + delta.num_seconds(),
            };
            (from, until)
        })
        .collect();
    let is_truncated = spans.len() >= limit;
    let reaches_range_end = spans.iter().any(|(from, _)| *from >= end);
    if is_truncated && !reaches_range_end {
        return true;
    }
    spans
        .iter()
        .any(|(from, until)| *from < end && (*until > start || (*until == *from && *from >= start)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(extra: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:abc-1\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260310T090000Z\r\nDTEND:20260310T100000Z\r\nSUMMARY:Planning\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    }

    #[test]
    fn plain_events_get_exact_bounds() {
        let found = extract(&event("")).unwrap();
        assert_eq!(found.uid, "abc-1");
        assert_eq!(found.component, "VEVENT");
        assert_eq!(found.first_start, Some(1_773_133_200));
        assert_eq!(found.last_end, Some(1_773_136_800));
        assert!(!found.is_recurring);
        assert!(found.search_text.contains("planning"));
    }

    #[test]
    fn bounded_rules_get_an_end_and_unbounded_ones_do_not() {
        let bounded = extract(&event("RRULE:FREQ=DAILY;COUNT=3\r\n")).unwrap();
        assert!(bounded.is_recurring);
        assert_eq!(bounded.last_end, Some(1_773_136_800 + 2 * 86_400));
        let open = extract(&event("RRULE:FREQ=DAILY\r\n")).unwrap();
        assert_eq!(open.last_end, None);
    }

    #[test]
    fn rejects_objects_without_a_uid_mixed_uids_and_garbage() {
        assert!(extract("garbage").is_err());
        assert!(extract(&event("").replace("UID:abc-1\r\n", "")).is_err());
        let mixed = event("").replace(
            "END:VEVENT\r\n",
            "END:VEVENT\r\nBEGIN:VEVENT\r\nUID:other\r\nDTSTART:20260311T090000Z\r\nEND:VEVENT\r\n",
        );
        assert!(extract(&mixed).is_err());
    }

    #[test]
    fn range_checks_expand_recurrences_within_a_budget() {
        let weekly = event("RRULE:FREQ=WEEKLY\r\n");
        let mut budget = QUERY_BUDGET;
        let in_may = (1_777_593_600, 1_780_272_000);
        assert!(occurs_between(&weekly, in_may.0, in_may.1, &mut budget));
        assert!(!occurs_between(&event(""), in_may.0, in_may.1, &mut budget));
        let mut tiny = 3;
        assert!(
            occurs_between(
                &event("RRULE:FREQ=SECONDLY\r\n"),
                0,
                4_000_000_000,
                &mut tiny
            ),
            "an exhausted budget includes the object"
        );
        assert_eq!(tiny, 0);
    }

    #[test]
    fn hostile_rules_are_cut_off_quickly() {
        let started = std::time::Instant::now();
        let hostile = event("RRULE:FREQ=SECONDLY;COUNT=999999999\r\n");
        let found = extract(&hostile).unwrap();
        assert_eq!(found.last_end, None);
        let mut budget = QUERY_BUDGET;
        assert!(!occurs_between(&hostile, 0, 1, &mut budget));
        assert!(
            budget < QUERY_BUDGET,
            "the expansion was charged to the budget"
        );
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn a_rule_that_never_matches_ends_without_an_occurrence_after_the_start() {
        let started = std::time::Instant::now();
        for rule in [
            "FREQ=SECONDLY;BYMONTH=2;BYMONTHDAY=30",
            "FREQ=DAILY;BYMONTH=2;BYMONTHDAY=31",
            "FREQ=YEARLY;BYMONTH=4;BYMONTHDAY=31;INTERVAL=4000000",
        ] {
            let mut budget = QUERY_BUDGET;
            let object = event(&format!("RRULE:{rule}\r\n"));
            assert!(
                !occurs_between(&object, 4_000_000_000, 4_000_086_400, &mut budget),
                "{rule}"
            );
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }
}
