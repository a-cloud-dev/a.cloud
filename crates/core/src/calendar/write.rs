use std::collections::BTreeMap;

use super::model::{
    EventFields, EventKind, EventPatch, EventStatus, FreeBusyStatus, Participant, ParticipantKind,
    ParticipantRole, ParticipationStatus, Privacy,
};
use super::read::{
    BUFFER_AFTER_PROP, BUFFER_BEFORE_PROP, KIND_PROP, alert_minutes, duration_seconds, links,
    participant, participants, start_of,
};
use super::schedule::{full, plain};
use super::time::{When, format_duration, local_of, parse_duration, parse_local};
use crate::Result;
use acloud_ical::{Node, Prop, escape};

fn set_text(node: &mut Node, name: &str, value: &str) {
    if value.is_empty() && name != "SUMMARY" {
        node.remove(name);
    } else {
        node.replace(Prop::new(name, &[], &escape(value)));
    }
}

fn set_marker(node: &mut Node, name: &str, value: Option<String>) {
    match value {
        Some(value) => node.replace(Prop::new(name, &[], &value)),
        None => node.remove(name),
    }
}

fn end_of(start: &When, seconds: i64) -> When {
    match start {
        When::Date(date) => When::Date(*date + chrono::Duration::days((seconds / 86_400).max(1))),
        When::Zoned(name, _) => {
            let local = local_of(Some(name), start.instant() + seconds);
            When::Zoned(name.clone(), local)
        }
        other => other.with_local(other.local() + chrono::Duration::seconds(seconds)),
    }
}

fn apply_time(node: &mut Node, patch: &EventPatch) -> Result<()> {
    if patch.start.is_none()
        && patch.time_zone.is_none()
        && patch.show_without_time.is_none()
        && patch.duration.is_none()
    {
        return Ok(());
    }
    let current = start_of(node)?;
    let seconds = duration_seconds(node, &current);
    let was_date = current.is_date();
    let is_date = patch.show_without_time.unwrap_or(was_date);
    let local = match &patch.start {
        Some(text) => parse_local(text)?,
        None => current.local(),
    };
    let zone = match &patch.time_zone {
        Some(zone) => zone.clone(),
        None => current.zone_name(),
    };
    let wanted = match patch.duration.as_deref().map(parse_duration) {
        Some(Some(value)) => value,
        _ if is_date && !was_date => seconds.max(86_400),
        _ if !is_date && was_date => 3600,
        _ => seconds,
    };
    let start = When::build(local, zone.as_deref(), is_date);
    if start == current && wanted == seconds {
        return Ok(());
    }
    node.replace(start.prop("DTSTART"));
    if node.get("DURATION").is_some() && node.get("DTEND").is_none() {
        node.replace(Prop::new(
            "DURATION",
            &[],
            &format_duration(wanted, is_date),
        ));
    } else if wanted > 0 || is_date {
        node.replace(end_of(&start, wanted).prop("DTEND"));
        node.remove("DURATION");
    } else {
        node.remove("DTEND");
    }
    Ok(())
}

fn quote(value: &str) -> String {
    let clean = value.replace('"', "");
    if clean.contains([';', ':', ',']) {
        format!("\"{clean}\"")
    } else {
        clean
    }
}

fn person_prop(existing: Option<&Prop>, person: &Participant) -> Prop {
    let is_owner = person.roles.contains(&ParticipantRole::Owner);
    let before = existing.map(|prop| participant(prop, prop.name == "ORGANIZER"));
    let mut prop = existing.cloned().unwrap_or_else(|| {
        Prop::new(
            if is_owner { "ORGANIZER" } else { "ATTENDEE" },
            &[],
            &full(&person.email),
        )
    });
    let changed = |keep: fn(&Participant) -> bool| {
        before.as_ref().is_none_or(|old| keep(old) != keep(person))
    };
    if !person.name.is_empty() && before.as_ref().is_none_or(|old| old.name != person.name) {
        prop = prop.with_param("CN", &quote(&person.name));
    }
    if !is_owner
        && (before.is_none() || before.as_ref().is_some_and(|old| old.roles != person.roles))
    {
        let role = [
            (ParticipantRole::Chair, "CHAIR"),
            (ParticipantRole::Optional, "OPT-PARTICIPANT"),
            (ParticipantRole::Informational, "NON-PARTICIPANT"),
        ]
        .into_iter()
        .find(|(wanted, _)| person.roles.contains(wanted))
        .map_or("REQ-PARTICIPANT", |(_, code)| code);
        prop = prop.with_param("ROLE", role);
    }
    if !is_owner && changed(|who| who.participation_status == ParticipationStatus::NeedsAction)
        || before
            .as_ref()
            .is_some_and(|old| old.participation_status != person.participation_status)
    {
        let status = match person.participation_status {
            ParticipationStatus::NeedsAction => "NEEDS-ACTION",
            ParticipationStatus::Accepted => "ACCEPTED",
            ParticipationStatus::Declined => "DECLINED",
            ParticipationStatus::Tentative => "TENTATIVE",
            ParticipationStatus::Delegated => "DELEGATED",
        };
        prop = prop.with_param("PARTSTAT", status);
    }
    if before.as_ref().is_none_or(|old| old.kind != person.kind) {
        match person.kind {
            ParticipantKind::Individual => prop = prop.without_param("CUTYPE"),
            ParticipantKind::Group => prop = prop.with_param("CUTYPE", "GROUP"),
            ParticipantKind::Resource => prop = prop.with_param("CUTYPE", "RESOURCE"),
            ParticipantKind::Location => prop = prop.with_param("CUTYPE", "ROOM"),
        }
    }
    prop
}

fn key_of_prop(prop: &Prop) -> String {
    plain(&prop.value).to_lowercase()
}

fn apply_participants(node: &mut Node, wanted: &BTreeMap<String, Participant>) {
    let current = participants(node);
    node.retain_props(|prop| {
        !matches!(prop.name.as_str(), "ATTENDEE" | "ORGANIZER")
            || wanted.contains_key(&key_of_prop(prop))
    });
    for (key, person) in wanted {
        if current.get(key) == Some(person) {
            continue;
        }
        let existing = node
            .props()
            .find(|prop| {
                matches!(prop.name.as_str(), "ATTENDEE" | "ORGANIZER") && key_of_prop(prop) == *key
            })
            .cloned();
        let rebuilt = person_prop(existing.as_ref(), person);
        if existing.is_some() {
            node.map_props(|prop| {
                (matches!(prop.name.as_str(), "ATTENDEE" | "ORGANIZER")
                    && key_of_prop(prop) == *key)
                    .then(|| rebuilt.clone())
            });
        } else {
            node.push(rebuilt);
        }
    }
}

fn apply_links(node: &mut Node, wanted: &BTreeMap<String, super::model::Link>) {
    if links(node) == *wanted {
        return;
    }
    node.retain_props(|prop| prop.name != "ATTACH" || prop.param("ENCODING").is_some());
    for link in wanted.values() {
        let mut prop = Prop::new("ATTACH", &[], &link.href);
        if !link.title.is_empty() {
            prop = prop.with_param("FILENAME", &quote(&link.title));
        }
        if let Some(content_type) = &link.content_type {
            prop = prop.with_param("FMTTYPE", content_type);
        }
        node.push(prop);
    }
}

fn apply_alerts(node: &mut Node, wanted: &[super::model::AlertOffset]) {
    let mut missing: Vec<u32> = wanted.iter().map(|alert| alert.minutes_before).collect();
    node.items.retain(|item| match item {
        acloud_ical::Item::Node(alarm) if alarm.name == "VALARM" => match alert_minutes(alarm) {
            Some(minutes) => missing
                .iter()
                .position(|wanted| *wanted == minutes)
                .map(|index| missing.remove(index))
                .is_some(),
            None => true,
        },
        _ => true,
    });
    let title = node.text("SUMMARY").unwrap_or_default();
    for minutes in missing {
        let mut alarm = Node::new("VALARM");
        alarm.push(Prop::new("ACTION", &[], "DISPLAY"));
        alarm.push(Prop::new("DESCRIPTION", &[], &escape(&title)));
        alarm.push(Prop::new(
            "TRIGGER",
            &[],
            &format!("-{}", format_duration(i64::from(minutes) * 60, false)),
        ));
        node.items.push(acloud_ical::Item::Node(alarm));
    }
}

fn apply_flags(node: &mut Node, patch: &EventPatch) {
    if let Some(status) = patch.status {
        let code = match status {
            EventStatus::Confirmed => "CONFIRMED",
            EventStatus::Tentative => "TENTATIVE",
            EventStatus::Cancelled => "CANCELLED",
        };
        node.replace(Prop::new("STATUS", &[], code));
    }
    if let Some(busy) = patch.free_busy_status {
        let code = if busy == FreeBusyStatus::Free {
            "TRANSPARENT"
        } else {
            "OPAQUE"
        };
        node.replace(Prop::new("TRANSP", &[], code));
    }
    if let Some(privacy) = patch.privacy {
        set_marker(
            node,
            "CLASS",
            match privacy {
                Privacy::Public => None,
                Privacy::Private => Some("PRIVATE".to_owned()),
                Privacy::Secret => Some("CONFIDENTIAL".to_owned()),
            },
        );
    }
}

fn apply_markers(node: &mut Node, patch: &EventPatch) {
    if let Some(color) = &patch.color {
        set_marker(node, "COLOR", color.clone());
    }
    if let Some(kind) = patch.kind {
        let code = match kind {
            EventKind::Event => None,
            EventKind::Focus => Some("focus".to_owned()),
            EventKind::Travel => Some("travel".to_owned()),
            EventKind::Holiday => Some("holiday".to_owned()),
            EventKind::Birthday => Some("birthday".to_owned()),
        };
        set_marker(node, KIND_PROP, code);
    }
    if let Some(minutes) = patch.buffer_before {
        set_marker(
            node,
            BUFFER_BEFORE_PROP,
            (minutes > 0).then(|| minutes.to_string()),
        );
    }
    if let Some(minutes) = patch.buffer_after {
        set_marker(
            node,
            BUFFER_AFTER_PROP,
            (minutes > 0).then(|| minutes.to_string()),
        );
    }
}

fn apply_lists(node: &mut Node, patch: &EventPatch) {
    if let Some(wanted) = &patch.participants {
        apply_participants(node, wanted);
    }
    if let Some(wanted) = &patch.links {
        apply_links(node, wanted);
    }
    if let Some(wanted) = &patch.alerts {
        apply_alerts(node, wanted);
    }
}

pub fn apply(node: &mut Node, patch: &EventPatch) -> Result<()> {
    if let Some(title) = &patch.title {
        set_text(node, "SUMMARY", title);
    }
    if let Some(text) = &patch.description {
        set_text(node, "DESCRIPTION", text);
    }
    if let Some(text) = &patch.location {
        set_text(node, "LOCATION", text);
    }
    apply_time(node, patch)?;
    apply_flags(node, patch);
    apply_markers(node, patch);
    apply_lists(node, patch);
    Ok(())
}

pub fn full_patch(fields: &EventFields) -> EventPatch {
    EventPatch {
        title: Some(fields.title.clone()),
        description: Some(fields.description.clone()),
        location: Some(fields.location.clone()),
        start: Some(fields.start.clone()),
        time_zone: Some(fields.time_zone.clone()),
        duration: Some(fields.duration.clone()),
        show_without_time: Some(fields.show_without_time),
        status: Some(fields.status),
        free_busy_status: Some(fields.free_busy_status),
        privacy: Some(fields.privacy),
        color: Some(fields.color.clone()),
        participants: Some(fields.participants.clone()),
        links: Some(fields.links.clone()),
        alerts: Some(fields.alerts.clone()),
        kind: Some(fields.kind),
        buffer_before: Some(fields.buffer_before),
        buffer_after: Some(fields.buffer_after),
    }
}
