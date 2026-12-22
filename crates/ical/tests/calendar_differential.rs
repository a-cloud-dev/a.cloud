#![expect(clippy::unwrap_used)]

use calcard::icalendar::{ICalendar, ICalendarComponent, ICalendarValue};

use acloud_ical::{Node, parse, unescape};

const FIXTURES: [(&str, &str); 5] = [
    (
        "nextcloud_weekly",
        include_str!("fixtures/nextcloud_weekly.ics"),
    ),
    ("apple_monthly", include_str!("fixtures/apple_monthly.ics")),
    (
        "thunderbird_allday",
        include_str!("fixtures/thunderbird_allday.ics"),
    ),
    (
        "google_monthday",
        include_str!("fixtures/google_monthday.ics"),
    ),
    (
        "floating_daily",
        include_str!("fixtures/floating_daily.ics"),
    ),
];

fn fixture(name: &str) -> &'static str {
    FIXTURES
        .iter()
        .find(|(found, _)| *found == name)
        .map(|(_, data)| *data)
        .unwrap()
}

#[derive(Debug, PartialEq)]
struct Line {
    name: String,
    text: Option<String>,
}

type Flat = Vec<(String, Vec<Line>)>;

fn flatten_ours(node: &Node, out: &mut Flat) {
    let lines = node
        .props()
        .map(|prop| Line {
            name: prop.name.clone(),
            text: Some(unescape(&prop.value)),
        })
        .collect();
    out.push((node.name.clone(), lines));
    for child in node.nodes() {
        flatten_ours(child, out);
    }
}

fn text_of(values: &[ICalendarValue]) -> Option<String> {
    let texts: Option<Vec<&str>> = values
        .iter()
        .map(|value| match value {
            ICalendarValue::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    texts.map(|texts| texts.join(","))
}

fn flatten_theirs(calendar: &ICalendar, component: &ICalendarComponent, out: &mut Flat) {
    let lines = component
        .entries
        .iter()
        .map(|entry| Line {
            name: entry.name.as_str().to_ascii_uppercase(),
            text: text_of(&entry.values),
        })
        .collect();
    out.push((component.component_type.as_str().to_owned(), lines));
    for id in &component.component_ids {
        flatten_theirs(calendar, calendar.component_by_id(*id).unwrap(), out);
    }
}

fn both(data: &str) -> (Flat, Flat) {
    let mut ours = Vec::new();
    flatten_ours(&parse(data).unwrap(), &mut ours);
    let calendar = ICalendar::parse(data).unwrap();
    let mut theirs = Vec::new();
    flatten_theirs(&calendar, &calendar.components[0], &mut theirs);
    (ours, theirs)
}

fn value_in(data: &str, component: &str, property: &str) -> String {
    let (ours, _) = both(data);
    ours.into_iter()
        .filter(|(name, _)| name == component)
        .flat_map(|(_, lines)| lines)
        .find(|line| line.name == property)
        .and_then(|line| line.text)
        .unwrap()
}

fn raw_value(data: &str, property: &str) -> String {
    let root = parse(data).unwrap();
    root.nodes()
        .filter(|node| node.name == "VEVENT")
        .find_map(|node| node.get(property).map(|prop| prop.value.clone()))
        .unwrap()
}

#[test]
fn components_property_names_and_text_values_agree_with_calcard() {
    for (name, data) in FIXTURES {
        let (ours, theirs) = both(data);
        assert_eq!(ours.len(), theirs.len(), "{name}");
        for ((our_kind, our_lines), (their_kind, their_lines)) in ours.iter().zip(&theirs) {
            assert_eq!(our_kind, their_kind, "{name}");
            assert_eq!(our_lines.len(), their_lines.len(), "{name} {our_kind}");
            for (our, their) in our_lines.iter().zip(their_lines) {
                assert_eq!(our.name, their.name, "{name}");
                if their.text.is_some() && our.name != "X-UNKNOWN-PROP" {
                    assert_eq!(our.text, their.text, "{name} {}", our.name);
                }
            }
        }
    }
}

#[test]
fn escaping_folding_and_non_ascii_read_the_same() {
    let google = fixture("google_monthday");
    let description = value_in(google, "VEVENT", "DESCRIPTION");
    assert_eq!(
        description,
        "Agenda:\n1. Café-Budget, Q1\n2. 日本語のテスト; Rückblick\nPfad: C:\\share\\plan"
    );
    let apple = fixture("apple_monthly");
    assert_eq!(
        value_in(apple, "VEVENT", "SUMMARY"),
        "Book club – “Middlemarch”"
    );
    let attendee = parse(apple).unwrap();
    let event = attendee.nodes().find(|node| node.name == "VEVENT").unwrap();
    assert_eq!(
        event.get("ATTENDEE").unwrap().param("CN"),
        Some("Doe, Jane")
    );
    let location = event.get("X-APPLE-STRUCTURED-LOCATION").unwrap();
    assert_eq!(
        location.param("X-ADDRESS"),
        Some("Fifth Avenue, New York, NY 10018, United States")
    );
    assert_eq!(location.value, "geo:40.753182,-73.982253");
}

#[test]
fn calcard_splits_unknown_values_at_semicolons_and_ours_keeps_the_text() {
    let data = fixture("floating_daily");
    assert_eq!(
        value_in(data, "VEVENT", "X-UNKNOWN-PROP"),
        "keep this value; exactly"
    );
    let calendar = ICalendar::parse(data).unwrap();
    let entry = calendar
        .components
        .iter()
        .flat_map(|component| &component.entries)
        .find(|entry| entry.name.as_str() == "X-UNKNOWN-PROP")
        .unwrap();
    assert_eq!(entry.values.len(), 2);
}

#[test]
fn ours_round_trips_every_fixture_byte_for_byte() {
    for (name, data) in FIXTURES {
        assert_eq!(parse(data).unwrap().render(), data, "{name}");
    }
}

#[test]
fn calcard_round_trips_keep_unknown_properties_but_rewrite_lines() {
    for (name, data) in FIXTURES {
        let written = ICalendar::parse(data).unwrap().to_string();
        assert_ne!(written, data, "{name}");
        let (before, _) = both(data);
        let (after, _) = both(&written);
        let names = |flat: &Flat| -> Vec<Vec<String>> {
            flat.iter()
                .map(|(_, lines)| lines.iter().map(|line| line.name.clone()).collect())
                .collect()
        };
        assert_eq!(names(&before), names(&after), "{name}");
    }
    let apple = ICalendar::parse(fixture("apple_monthly"))
        .unwrap()
        .to_string();
    assert_eq!(
        raw_value(&apple, "X-APPLE-STRUCTURED-LOCATION"),
        "geo:40.753182\\,-73.982253"
    );
    let nextcloud = ICalendar::parse(fixture("nextcloud_weekly"))
        .unwrap()
        .to_string();
    assert_eq!(
        raw_value(&nextcloud, "RRULE"),
        "FREQ=WEEKLY;UNTIL=20260331T075959Z;BYDAY=MO,WE"
    );
    assert_eq!(
        raw_value(fixture("nextcloud_weekly"), "RRULE"),
        "FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=20260331T075959Z"
    );
}
