use super::address::{attendees, is_client_scheduled, key_of};
use crate::calendar::read::{events, master};
use acloud_ical::{Node, Prop};

pub(super) const VOLATILE: [&str; 3] = ["DTSTAMP", "LAST-MODIFIED", "SEQUENCE"];
pub(super) const MATERIAL: [&str; 7] = [
    "DTSTART",
    "DTEND",
    "DURATION",
    "RRULE",
    "EXDATE",
    "RDATE",
    "RECURRENCE-ID",
];
pub(super) const ANSWERS: [&str; 3] = ["ACCEPTED", "DECLINED", "TENTATIVE"];

pub(super) fn sig(prop: &Prop, skip_params: &[&str]) -> String {
    let params: Vec<String> = prop
        .params
        .iter()
        .filter(|(key, _)| !skip_params.contains(&key.as_str()))
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    format!("{}|{}|{}", prop.name, params.join(";"), prop.value)
}

pub(super) fn material(root: &Node) -> String {
    let mut lines: Vec<String> = Vec::new();
    for event in events(root) {
        lines.push("--".to_owned());
        lines.extend(
            event
                .props()
                .filter(|prop| MATERIAL.contains(&prop.name.as_str()))
                .map(|prop| sig(prop, &[])),
        );
    }
    lines.join("\n")
}

pub(super) fn significant(root: &Node) -> String {
    let mut lines: Vec<String> = Vec::new();
    for event in events(root) {
        lines.push("--".to_owned());
        for prop in event
            .props()
            .filter(|prop| !VOLATILE.contains(&prop.name.as_str()))
        {
            let skip: &[&str] = if prop.name == "ATTENDEE" {
                &[
                    "PARTSTAT",
                    "RSVP",
                    "SCHEDULE-STATUS",
                    "X-ACLOUD-NOT-NOTIFIED",
                ]
            } else {
                &[]
            };
            lines.push(sig(prop, skip));
        }
    }
    lines.join("\n")
}

pub(super) fn attendee_keys(root: &Node, skip: &[String]) -> Vec<(String, String, bool)> {
    let mut found: Vec<(String, String, bool)> = Vec::new();
    for event in events(root) {
        for prop in attendees(event) {
            let Some(key) = key_of(&prop.value) else {
                continue;
            };
            if skip.contains(&key) || found.iter().any(|(known, _, _)| *known == key) {
                continue;
            }
            found.push((key, prop.value.clone(), is_client_scheduled(prop)));
        }
    }
    found
}

pub(super) fn own_status(root: &Node, my_keys: &[String]) -> Option<String> {
    let head = master(root).ok()?;
    attendees(head)
        .find(|prop| key_of(&prop.value).is_some_and(|key| my_keys.contains(&key)))
        .map(|prop| {
            prop.param("PARTSTAT")
                .unwrap_or("NEEDS-ACTION")
                .to_ascii_uppercase()
        })
}

pub(super) fn set_attendee_params(
    root: &mut Node,
    my_keys: &[String],
    reset: bool,
    statuses: &[(String, bool)],
) {
    for node in root.nodes_mut().filter(|node| node.name == "VEVENT") {
        node.map_props(|prop| {
            if prop.name != "ATTENDEE" {
                return None;
            }
            let key = key_of(&prop.value)?;
            if my_keys.contains(&key) {
                return None;
            }
            let mut next = prop.clone();
            if reset {
                next = next
                    .with_param("PARTSTAT", "NEEDS-ACTION")
                    .with_param("RSVP", "TRUE");
            }
            if let Some((_, internal)) = statuses.iter().find(|(known, _)| *known == key) {
                next = if *internal {
                    next.with_param("SCHEDULE-STATUS", "1.2")
                        .without_param("X-ACLOUD-NOT-NOTIFIED")
                } else {
                    next.with_param("SCHEDULE-STATUS", "5.1")
                        .with_param("X-ACLOUD-NOT-NOTIFIED", "TRUE")
                };
            }
            Some(next)
        });
    }
}
