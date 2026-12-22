use calcard::icalendar::{ICalendar, ICalendarRecurrenceRule, ICalendarValue};
use chrono::NaiveDate;

use super::range::occurrences;
use super::rrule;
use super::time::When;
use acloud_ical::{Item, Node, Prop};

const FIXTURES: [(&str, &str); 5] = [
    (
        "nextcloud_weekly",
        include_str!("../../../ical/tests/fixtures/nextcloud_weekly.ics"),
    ),
    (
        "apple_monthly",
        include_str!("../../../ical/tests/fixtures/apple_monthly.ics"),
    ),
    (
        "thunderbird_allday",
        include_str!("../../../ical/tests/fixtures/thunderbird_allday.ics"),
    ),
    (
        "google_monthday",
        include_str!("../../../ical/tests/fixtures/google_monthday.ics"),
    ),
    (
        "floating_daily",
        include_str!("../../../ical/tests/fixtures/floating_daily.ics"),
    ),
];

fn fixture(name: &str) -> &'static str {
    FIXTURES
        .iter()
        .find(|(found, _)| *found == name)
        .map(|(_, data)| *data)
        .unwrap()
}

fn calcard_rule(value: &str) -> Option<ICalendarRecurrenceRule> {
    let data = format!(
        "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x\r\nDTSTART:20260302T090000Z\r\nRRULE:{value}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    let calendar = ICalendar::parse(data).ok()?;
    calendar
        .components
        .iter()
        .flat_map(|component| &component.entries)
        .find(|entry| entry.name.as_str() == "RRULE")
        .and_then(|entry| match entry.values.first() {
            Some(ICalendarValue::RecurrenceRule(rule)) => Some((**rule).clone()),
            _ => None,
        })
}

fn rules_with_start(node: &Node, out: &mut Vec<(String, When)>) {
    if let Some(start) = node.get("DTSTART").and_then(|prop| When::parse(prop).ok()) {
        for prop in node.all("RRULE") {
            out.push((prop.value.clone(), start.clone()));
        }
    }
    for child in node.nodes() {
        rules_with_start(child, out);
    }
}

fn every_rule() -> Vec<(String, When)> {
    let mut out = Vec::new();
    for (_, data) in FIXTURES {
        rules_with_start(&acloud_ical::parse(data).unwrap(), &mut out);
    }
    out
}

#[test]
fn our_rule_reading_agrees_with_calcard_on_every_fixture() {
    let rules = every_rule();
    assert!(rules.len() >= 9);
    for (text, start) in rules {
        let ours = rrule::parse(&text, &start).unwrap();
        let theirs = calcard_rule(&text).unwrap();
        assert_eq!(ours.count, theirs.count, "{text}");
        assert_eq!(ours.interval, theirs.interval.map(u32::from), "{text}");
        let month_days: Vec<i32> = theirs
            .bymonthday
            .iter()
            .map(|day| i32::from(*day))
            .collect();
        assert_eq!(ours.by_month_day.unwrap_or_default(), month_days, "{text}");
        let months: Vec<String> = theirs.bymonth.iter().map(ToString::to_string).collect();
        assert_eq!(ours.by_month.unwrap_or_default(), months, "{text}");
        let days = ours.by_day.unwrap_or_default();
        assert_eq!(days.len(), theirs.byday.len(), "{text}");
        for (our, their) in days.iter().zip(&theirs.byday) {
            assert_eq!(our.nth_of_period, their.ordwk.map(i32::from), "{text}");
        }
        let written = rrule::format(&rrule::parse(&text, &start).unwrap(), &start).unwrap();
        assert_eq!(calcard_rule(&written), Some(theirs), "{text}");
    }
}

#[test]
fn calcard_rule_reading_changes_values_that_ours_keeps() {
    let start = When::Utc(
        NaiveDate::from_ymd_opt(2026, 3, 2)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap(),
    );
    let wide = "FREQ=MONTHLY;BYMONTHDAY=200";
    assert_eq!(
        rrule::parse(wide, &start).unwrap().by_month_day,
        Some(vec![200])
    );
    assert_eq!(calcard_rule(wide).unwrap().bymonthday, vec![-56]);
    let zero = "FREQ=DAILY;COUNT=0";
    assert_eq!(rrule::parse(zero, &start).unwrap().count, Some(0));
    assert_eq!(calcard_rule(zero).unwrap().count, None);
    let negative = "FREQ=DAILY;INTERVAL=-2";
    assert!(rrule::parse(negative, &start).is_err());
    assert_eq!(calcard_rule(negative).unwrap().interval, Some(2));
}

fn rewrite_rules(node: &mut Node) {
    let start = node.get("DTSTART").and_then(|prop| When::parse(prop).ok());
    if let Some(start) = start {
        node.map_props(|prop| {
            (prop.name == "RRULE").then(|| {
                let rule = rrule::parse(&prop.value, &start).unwrap();
                Prop::new("RRULE", &[], &rrule::format(&rule, &start).unwrap())
            })
        });
    }
    for item in &mut node.items {
        if let Item::Node(child) = item {
            rewrite_rules(child);
        }
    }
}

const FROM: i64 = 1_767_225_600;
const TO: i64 = 1_861_920_000;

fn starts(data: &str) -> Vec<(i64, Option<String>)> {
    let root = acloud_ical::parse(data).unwrap();
    occurrences(&root, data, "e", FROM, TO, 5_000)
        .unwrap()
        .occurrences
        .into_iter()
        .map(|found| (found.start_ms / 1000, found.recurrence_id))
        .collect()
}

#[test]
fn expansion_is_the_same_after_our_rule_round_trip() {
    for (name, data) in FIXTURES {
        let mut root = acloud_ical::parse(data).unwrap();
        rewrite_rules(&mut root);
        let rewritten = root.render();
        assert_eq!(starts(data), starts(&rewritten), "{name}");
    }
}

fn at(date: (i32, u32, u32), hour: u32, minute: u32) -> i64 {
    NaiveDate::from_ymd_opt(date.0, date.1, date.2)
        .unwrap()
        .and_hms_opt(hour, minute, 0)
        .unwrap()
        .and_utc()
        .timestamp()
}

#[test]
fn expansion_honours_byday_until_exdate_and_overrides_across_dst() {
    let weekly = starts(fixture("nextcloud_weekly"));
    let expected: Vec<i64> = vec![
        at((2026, 3, 2), 8, 0),
        at((2026, 3, 4), 8, 0),
        at((2026, 3, 9), 8, 0),
        at((2026, 3, 16), 10, 0),
        at((2026, 3, 18), 8, 0),
        at((2026, 3, 23), 8, 0),
        at((2026, 3, 25), 8, 0),
        at((2026, 3, 30), 7, 0),
    ];
    let mut found: Vec<i64> = weekly.iter().map(|(start, _)| *start).collect();
    found.sort_unstable();
    assert_eq!(found, expected);
    assert!(
        weekly
            .iter()
            .any(|(start, rid)| *start == at((2026, 3, 16), 10, 0)
                && rid.as_deref() == Some("2026-03-16T09:00:00"))
    );
}

#[test]
fn expansion_honours_rdate_count_bymonthday_and_all_day() {
    let monthly = starts(fixture("apple_monthly"));
    assert_eq!(monthly.len(), 7);
    assert!(
        monthly
            .iter()
            .any(|(start, _)| *start == at((2026, 6, 25), 18, 0))
    );
    assert!(
        monthly
            .iter()
            .any(|(start, _)| *start == at((2026, 2, 10), 19, 0))
    );
    let google = starts(fixture("google_monthday"));
    assert_eq!(google.len(), 7);
    assert!(
        google
            .iter()
            .any(|(start, _)| *start == at((2026, 2, 28), 16, 0))
    );
    assert!(
        !google
            .iter()
            .any(|(start, _)| *start == at((2026, 3, 31), 16, 0))
    );
    let birthdays = starts(fixture("thunderbird_allday"));
    assert_eq!(birthdays.len(), 3);
    assert!(
        birthdays
            .iter()
            .any(|(start, _)| *start == at((2027, 4, 12), 0, 0))
    );
    let floating = starts(fixture("floating_daily"));
    let days: Vec<i64> = floating.iter().map(|(start, _)| *start).collect();
    assert_eq!(
        days,
        vec![
            at((2026, 3, 2), 8, 0),
            at((2026, 3, 4), 8, 0),
            at((2026, 3, 8), 8, 0),
            at((2026, 3, 10), 8, 0),
        ]
    );
}
