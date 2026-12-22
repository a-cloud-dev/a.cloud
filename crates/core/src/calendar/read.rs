use std::collections::BTreeMap;

use super::model::{
    AlertOffset, EventFields, EventKind, EventPatch, EventStatus, EventView, FreeBusyStatus, Link,
    LinkKind, Participant, ParticipantKind, ParticipantRole, ParticipationStatus, Privacy,
    RecurrenceOverride, RecurrenceRule,
};
use super::rrule;
use super::schedule::plain;
use super::time::{When, format_duration, format_local, local_of, parse_duration};
use crate::{Error, Result};
use acloud_ical::{Node, Prop, unescape};

pub const KIND_PROP: &str = "X-ACLOUD-KIND";
pub const BUFFER_BEFORE_PROP: &str = "X-ACLOUD-BUFFER-BEFORE";
pub const BUFFER_AFTER_PROP: &str = "X-ACLOUD-BUFFER-AFTER";

pub fn events(root: &Node) -> impl Iterator<Item = &Node> {
    root.nodes().filter(|node| node.name == "VEVENT")
}

pub fn master(root: &Node) -> Result<&Node> {
    events(root)
        .find(|node| node.get("RECURRENCE-ID").is_none())
        .or_else(|| events(root).next())
        .ok_or_else(|| Error::invalid("calendar-data", "the object has no event"))
}

pub fn start_of(node: &Node) -> Result<When> {
    let prop = node
        .get("DTSTART")
        .ok_or_else(|| Error::invalid("calendar-data", "the event has no start"))?;
    When::parse(prop)
}

pub fn duration_seconds(node: &Node, start: &When) -> i64 {
    if let Some(end) = node.get("DTEND").and_then(|prop| When::parse(prop).ok()) {
        return (end.instant() - start.instant()).max(0);
    }
    if let Some(text) = node.get("DURATION") {
        return parse_duration(&text.value).unwrap_or(0).max(0);
    }
    if start.is_date() { 86_400 } else { 0 }
}

pub fn key_of(when: &When, zone: Option<&str>) -> String {
    match (when, zone) {
        (When::Date(_) | When::Floating(_), _) => format_local(when.local()),
        (_, zone) if when.zone_name().as_deref() == zone => format_local(when.local()),
        (_, zone) => format_local(local_of(zone, when.instant())),
    }
}

pub fn participant(prop: &Prop, is_organizer: bool) -> Participant {
    let mut roles = Vec::new();
    if is_organizer {
        roles.push(ParticipantRole::Owner);
    }
    roles.push(match prop.param("ROLE") {
        Some("CHAIR") => ParticipantRole::Chair,
        Some("OPT-PARTICIPANT") => ParticipantRole::Optional,
        Some("NON-PARTICIPANT") => ParticipantRole::Informational,
        _ => ParticipantRole::Attendee,
    });
    if is_organizer {
        roles.retain(|role| *role != ParticipantRole::Attendee);
    }
    Participant {
        name: prop.param("CN").unwrap_or_default().to_owned(),
        email: plain(&prop.value),
        roles,
        participation_status: match prop.param("PARTSTAT") {
            Some("ACCEPTED") => ParticipationStatus::Accepted,
            Some("DECLINED") => ParticipationStatus::Declined,
            Some("TENTATIVE") => ParticipationStatus::Tentative,
            Some("DELEGATED") => ParticipationStatus::Delegated,
            _ => ParticipationStatus::NeedsAction,
        },
        kind: match prop.param("CUTYPE") {
            Some("GROUP") => ParticipantKind::Group,
            Some("RESOURCE") => ParticipantKind::Resource,
            Some("ROOM") => ParticipantKind::Location,
            _ => ParticipantKind::Individual,
        },
    }
}

pub fn participants(node: &Node) -> BTreeMap<String, Participant> {
    let mut found = BTreeMap::new();
    for prop in node.all("ORGANIZER") {
        found.insert(plain(&prop.value).to_lowercase(), participant(prop, true));
    }
    for prop in node.all("ATTENDEE") {
        let key = plain(&prop.value).to_lowercase();
        found.entry(key).or_insert_with(|| participant(prop, false));
    }
    found
}

pub fn links(node: &Node) -> BTreeMap<String, Link> {
    node.all("ATTACH")
        .filter(|prop| prop.param("ENCODING").is_none())
        .map(|prop| {
            let title = prop
                .param("FILENAME")
                .or_else(|| prop.param("LABEL"))
                .map_or_else(
                    || prop.value.rsplit('/').next().unwrap_or_default().to_owned(),
                    str::to_owned,
                );
            let link = Link {
                href: prop.value.clone(),
                kind: LinkKind::Other,
                title,
                rel: None,
                content_type: prop.param("FMTTYPE").map(str::to_owned),
            };
            (prop.value.clone(), link)
        })
        .collect()
}

pub fn alert_minutes(alarm: &Node) -> Option<u32> {
    let trigger = alarm.get("TRIGGER")?;
    if trigger.param("VALUE") == Some("DATE-TIME") || trigger.param("RELATED") == Some("END") {
        return None;
    }
    let seconds = parse_duration(&trigger.value)?;
    u32::try_from(-seconds / 60).ok().filter(|_| seconds <= 0)
}

fn alerts(node: &Node) -> Vec<AlertOffset> {
    node.nodes()
        .filter(|child| child.name == "VALARM")
        .filter_map(alert_minutes)
        .map(|minutes_before| AlertOffset { minutes_before })
        .collect()
}

fn number(node: &Node, name: &str) -> u32 {
    node.get(name)
        .and_then(|prop| prop.value.parse().ok())
        .unwrap_or(0)
}

pub fn fields(node: &Node) -> Result<EventFields> {
    let start = start_of(node)?;
    let is_date = start.is_date();
    let seconds = duration_seconds(node, &start);
    Ok(EventFields {
        title: node.text("SUMMARY").unwrap_or_default(),
        description: node.text("DESCRIPTION").unwrap_or_default(),
        location: node.text("LOCATION").unwrap_or_default(),
        start: format_local(start.local()),
        time_zone: start.zone_name(),
        duration: format_duration(seconds, is_date),
        show_without_time: is_date,
        status: match node
            .get("STATUS")
            .map(|prop| prop.value.to_ascii_uppercase())
            .as_deref()
        {
            Some("TENTATIVE") => EventStatus::Tentative,
            Some("CANCELLED") => EventStatus::Cancelled,
            _ => EventStatus::Confirmed,
        },
        free_busy_status: match node
            .get("TRANSP")
            .map(|prop| prop.value.to_ascii_uppercase())
            .as_deref()
        {
            Some("TRANSPARENT") => FreeBusyStatus::Free,
            _ => FreeBusyStatus::Busy,
        },
        privacy: match node
            .get("CLASS")
            .map(|prop| prop.value.to_ascii_uppercase())
            .as_deref()
        {
            Some("PRIVATE") => Privacy::Private,
            Some("CONFIDENTIAL") => Privacy::Secret,
            _ => Privacy::Public,
        },
        color: node.text("COLOR"),
        participants: participants(node),
        links: links(node),
        alerts: alerts(node),
        kind: match node
            .get(KIND_PROP)
            .map(|prop| prop.value.to_ascii_lowercase())
            .as_deref()
        {
            Some("focus") => EventKind::Focus,
            Some("travel") => EventKind::Travel,
            Some("holiday") => EventKind::Holiday,
            Some("birthday") => EventKind::Birthday,
            _ => EventKind::Event,
        },
        buffer_before: number(node, BUFFER_BEFORE_PROP),
        buffer_after: number(node, BUFFER_AFTER_PROP),
    })
}

pub fn diff(base: &EventFields, other: &EventFields, recurrence_id: &str) -> EventPatch {
    fn changed<T: PartialEq + Clone>(base: &T, other: &T) -> Option<T> {
        (base != other).then(|| other.clone())
    }
    EventPatch {
        title: changed(&base.title, &other.title),
        description: changed(&base.description, &other.description),
        location: changed(&base.location, &other.location),
        start: (other.start != recurrence_id).then(|| other.start.clone()),
        time_zone: changed(&base.time_zone, &other.time_zone),
        duration: changed(&base.duration, &other.duration),
        show_without_time: changed(&base.show_without_time, &other.show_without_time),
        status: changed(&base.status, &other.status),
        free_busy_status: changed(&base.free_busy_status, &other.free_busy_status),
        privacy: changed(&base.privacy, &other.privacy),
        color: changed(&base.color, &other.color),
        participants: changed(&base.participants, &other.participants),
        links: changed(&base.links, &other.links),
        alerts: changed(&base.alerts, &other.alerts),
        kind: changed(&base.kind, &other.kind),
        buffer_before: changed(&base.buffer_before, &other.buffer_before),
        buffer_after: changed(&base.buffer_after, &other.buffer_after),
    }
}

fn exdate_keys(node: &Node, zone: Option<&str>) -> Vec<String> {
    let mut keys = Vec::new();
    for prop in node.all("EXDATE") {
        for value in prop.value.split(',') {
            let single = Prop::new(
                "EXDATE",
                &prop
                    .params
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect::<Vec<_>>(),
                value,
            );
            if let Ok(when) = When::parse(&single) {
                keys.push(key_of(&when, zone));
            }
        }
    }
    keys
}

pub fn rules(node: &Node, start: &When) -> Vec<RecurrenceRule> {
    node.all("RRULE")
        .filter_map(|prop| rrule::parse(&prop.value, start).ok())
        .collect()
}

pub fn updated(node: &Node) -> String {
    node.get("LAST-MODIFIED")
        .or_else(|| node.get("DTSTAMP"))
        .and_then(|prop| When::parse(prop).ok())
        .map(|when| format!("{}Z", format_local(when.local())))
        .unwrap_or_default()
}

pub fn view(root: &Node, calendar_id: &str) -> Result<EventView> {
    let master_node = master(root)?;
    let start = start_of(master_node)?;
    let base = fields(master_node)?;
    let zone = start.zone_name();
    let uid = unescape(
        &master_node
            .get("UID")
            .map(|prop| prop.value.clone())
            .unwrap_or_default(),
    );
    let mut overrides: BTreeMap<String, RecurrenceOverride> = BTreeMap::new();
    for key in exdate_keys(master_node, zone.as_deref()) {
        overrides.insert(
            key,
            RecurrenceOverride {
                excluded: Some(true),
                ..RecurrenceOverride::default()
            },
        );
    }
    for node in events(root)
        .filter(|node| node.get("RECURRENCE-ID").is_some() && !std::ptr::eq(*node, master_node))
    {
        let Some(when) = node
            .get("RECURRENCE-ID")
            .and_then(|prop| When::parse(prop).ok())
        else {
            continue;
        };
        let key = key_of(&when, zone.as_deref());
        let patch = diff(&base, &fields(node)?, &key);
        overrides.insert(
            key,
            RecurrenceOverride {
                patch,
                excluded: None,
            },
        );
    }
    Ok(EventView {
        id: format!("{calendar_id}/{uid}"),
        calendar_id: calendar_id.to_owned(),
        recurrence_rules: rules(master_node, &start),
        excluded_recurrence_rules: Vec::new(),
        recurrence_overrides: overrides,
        sequence: number(master_node, "SEQUENCE").into(),
        updated: updated(master_node),
        uid,
        fields: base,
    })
}
