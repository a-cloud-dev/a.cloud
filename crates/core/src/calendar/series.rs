use calcard::common::timezone::Tz;
use calcard::icalendar::ICalendar;
use chrono::Duration;

use super::model::{RecurrenceRule, Weekday};
use super::read::{duration_seconds, key_of, master, start_of};
use super::rrule;
use super::time::{When, format_local, parse_local};
use crate::Result;
use acloud_ical::{Item, Node, Prop};

const COUNT_LIMIT: usize = 20_000;

pub(super) fn shift_weekday(day: Weekday, delta: i64) -> Weekday {
    const ORDER: [Weekday; 7] = [
        Weekday::Mo,
        Weekday::Tu,
        Weekday::We,
        Weekday::Th,
        Weekday::Fr,
        Weekday::Sa,
        Weekday::Su,
    ];
    let index = ORDER.iter().position(|found| *found == day).unwrap_or(0) as i64;
    ORDER[usize::try_from((index + delta).rem_euclid(7)).unwrap_or(0)]
}

pub(super) fn shift_rule(rule: &RecurrenceRule, day_delta: i64) -> RecurrenceRule {
    let mut next = rule.clone();
    if day_delta == 0 {
        return next;
    }
    if let Some(days) = &mut next.by_day {
        for entry in days.iter_mut() {
            entry.day = shift_weekday(entry.day, day_delta);
        }
    }
    if let Some(days) = &mut next.by_month_day {
        for day in days.iter_mut() {
            let moved = i64::from(*day) + day_delta;
            if *day > 0 && (1..=28).contains(&moved) {
                *day = i32::try_from(moved).unwrap_or(*day);
            }
        }
    }
    next
}

pub(super) fn set_rules(node: &mut Node, rules: &[RecurrenceRule]) -> Result<()> {
    let start = start_of(node)?;
    node.remove("RRULE");
    for rule in rules {
        node.push(Prop::new("RRULE", &[], &rrule::format(rule, &start)?));
    }
    Ok(())
}

pub(super) fn current_rules(node: &Node) -> Result<Vec<RecurrenceRule>> {
    let start = start_of(node)?;
    node.all("RRULE")
        .map(|prop| rrule::parse(&prop.value, &start))
        .collect()
}

pub(super) fn occurrence_when(base: &When, recurrence_id: &str) -> Result<When> {
    Ok(base.with_local(parse_local(recurrence_id)?))
}

pub(super) fn matching_key(node: &Node, key: &str, zone: Option<&str>) -> bool {
    node.get("RECURRENCE-ID")
        .and_then(|prop| When::parse(prop).ok())
        .is_some_and(|when| key_of(&when, zone) == key)
}

pub(super) fn exdate_keys_of(prop: &Prop, zone: Option<&str>) -> Vec<(String, Prop)> {
    let params: Vec<(&str, &str)> = prop
        .params
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    prop.value
        .split(',')
        .filter_map(|value| {
            let single = Prop::new("EXDATE", &params, value);
            When::parse(&single)
                .ok()
                .map(|when| (key_of(&when, zone), single))
        })
        .collect()
}

pub(super) fn rewrite_exdates(
    node: &mut Node,
    zone: Option<&str>,
    keep: impl Fn(&str) -> bool,
    add: Option<(String, Prop)>,
) {
    let existing: Vec<(String, Prop)> = node
        .all("EXDATE")
        .flat_map(|prop| exdate_keys_of(prop, zone))
        .collect();
    let changed = existing.iter().any(|(key, _)| !keep(key)) || add.is_some();
    if !changed {
        return;
    }
    node.remove("EXDATE");
    for (key, prop) in existing.into_iter().filter(|(key, _)| keep(key)).chain(add) {
        let _ = key;
        node.push(prop);
    }
}

pub(super) fn new_override(master_node: &Node, when: &When) -> Result<Node> {
    let seconds = duration_seconds(master_node, &start_of(master_node)?);
    let mut node = master_node.clone();
    for name in ["RRULE", "RDATE", "EXRULE", "EXDATE", "RECURRENCE-ID"] {
        node.remove(name);
    }
    node.replace(when.prop("RECURRENCE-ID"));
    node.replace(when.prop("DTSTART"));
    if node.get("DURATION").is_none() {
        let end = if let When::Date(date) = when {
            When::Date(*date + Duration::seconds(seconds.max(86_400)))
        } else {
            when.with_local(when.local() + Duration::seconds(seconds))
        };
        if seconds > 0 || when.is_date() {
            node.replace(end.prop("DTEND"));
        }
    }
    Ok(node)
}

pub(super) fn occurrences_before(head: &Node, split: i64) -> usize {
    let mut probe = Node::new("VCALENDAR");
    probe.push(Prop::new("VERSION", &[], "2.0"));
    let mut single = head.clone();
    single.remove("EXDATE");
    probe.items.push(Item::Node(single));
    let Ok(calendar) = ICalendar::parse(probe.render()) else {
        return 0;
    };
    calendar
        .expand_dates(Tz::UTC, COUNT_LIMIT)
        .events
        .iter()
        .filter(|event| event.start.timestamp() < split)
        .count()
}

pub(super) fn cut_head(
    head: &mut Node,
    when: &When,
    zone: Option<&str>,
    cut_key: &str,
) -> Result<()> {
    let before = when.local() - Duration::seconds(1);
    let mut rules = current_rules(head)?;
    for rule in &mut rules {
        rule.count = None;
        rule.until = Some(format_local(before));
    }
    set_rules(head, &rules)?;
    rewrite_exdates(head, zone, |key| key < cut_key, None);
    Ok(())
}

pub(super) fn drop_overrides_from(root: &mut Node, zone: Option<&str>, cut_key: &str) {
    root.items.retain(|item| match item {
        Item::Node(node) if node.name == "VEVENT" && node.get("RECURRENCE-ID").is_some() => node
            .get("RECURRENCE-ID")
            .and_then(|prop| When::parse(prop).ok())
            .is_none_or(|when| key_of(&when, zone).as_str() < cut_key),
        _ => true,
    });
}

pub(super) fn split_context(
    root: &Node,
    rid: &str,
) -> Result<Option<(When, String, Option<String>)>> {
    let head = master(root)?;
    let base = start_of(head)?;
    let when = occurrence_when(&base, rid)?;
    if when.local() <= base.local() {
        return Ok(None);
    }
    let zone = base.zone_name();
    let key = key_of(&when, zone.as_deref());
    Ok(Some((when, key, zone)))
}
