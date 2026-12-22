use chrono::{Duration, NaiveDateTime};

use acloud_ical::{Item, Node, Prop};

use super::model::{EventPatch, RecurrenceRule, Scope};

use super::read::{duration_seconds, key_of, master, start_of};

use super::series::{
    current_rules, cut_head, drop_overrides_from, exdate_keys_of, matching_key, new_override,
    occurrence_when, occurrences_before, rewrite_exdates, set_rules, shift_rule, split_context,
};

use super::time::{When, format_local, parse_local};

use super::write;

use crate::{Error, Result};

pub struct Edit<'a> {
    pub scope: Scope,
    pub recurrence_id: Option<&'a str>,
    pub patch: &'a EventPatch,
    pub rules: Option<&'a [RecurrenceRule]>,
}

pub struct Outcome {
    pub head: Option<Node>,
    pub tail: Option<Node>,
}

fn bad(reason: &str) -> Error {
    Error::invalid("recurrence-id", reason)
}

fn is_master(node: &Node) -> bool {
    node.name == "VEVENT" && node.get("RECURRENCE-ID").is_none()
}

fn master_mut(root: &mut Node) -> Result<&mut Node> {
    root.nodes_mut()
        .find(|node| is_master(node))
        .ok_or_else(|| bad("the object has no series"))
}

pub fn stamp(node: &mut Node, now: NaiveDateTime) {
    let value = format!("{}Z", now.format("%Y%m%dT%H%M%S"));
    node.replace(Prop::new("DTSTAMP", &[], &value));
    node.replace(Prop::new("LAST-MODIFIED", &[], &value));
}

fn bump_sequence(node: &mut Node) {
    let current: i64 = node
        .get("SEQUENCE")
        .and_then(|prop| prop.value.parse().ok())
        .unwrap_or(0);
    node.replace(Prop::new("SEQUENCE", &[], &(current + 1).to_string()));
}

pub fn is_recurring(node: &Node) -> bool {
    node.get("RRULE").is_some() || node.get("RDATE").is_some()
}

fn edit_this(root: &mut Node, rid: &str, patch: &EventPatch, now: NaiveDateTime) -> Result<()> {
    let master_node = master(root)?.clone();
    let base = start_of(&master_node)?;
    let zone = base.zone_name();
    let when = occurrence_when(&base, rid)?;
    let key = key_of(&when, zone.as_deref());
    if let Some(existing) = root
        .nodes_mut()
        .find(|node| matching_key(node, &key, zone.as_deref()))
    {
        write::apply(existing, patch)?;
        stamp(existing, now);
    } else {
        let mut created = new_override(&master_node, &when)?;
        write::apply(&mut created, patch)?;
        stamp(&mut created, now);
        root.items.push(Item::Node(created));
    }
    let keep_zone = zone.clone();
    let head = master_mut(root)?;
    rewrite_exdates(head, keep_zone.as_deref(), |found| found != key, None);
    bump_sequence(head);
    stamp(head, now);
    Ok(())
}

fn edit_all(root: &mut Node, edit: &Edit<'_>, now: NaiveDateTime) -> Result<()> {
    let head = master_mut(root)?;
    let start = start_of(head)?;
    let mut patch = edit.patch.clone();
    let mut rules = edit.rules.map(<[RecurrenceRule]>::to_vec);
    if let (Some(rid), Some(new_start)) = (edit.recurrence_id, edit.patch.start.as_deref())
        && is_recurring(head)
    {
        let delta = parse_local(new_start)? - parse_local(rid)?;
        patch.start = Some(format_local(start.local() + delta));
        let day_delta = new_start
            .get(..10)
            .and_then(|a| rid.get(..10).map(|b| (a, b)))
            .map_or(0, |(a, b)| {
                let parse = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").ok();
                parse(a)
                    .zip(parse(b))
                    .map_or(0, |(x, y)| (x - y).num_days())
            });
        let base_rules = match &rules {
            Some(given) => given.clone(),
            None => current_rules(head)?,
        };
        rules = Some(
            base_rules
                .iter()
                .map(|rule| shift_rule(rule, day_delta))
                .collect(),
        );
    }
    write::apply(head, &patch)?;
    if let Some(rules) = &rules {
        set_rules(head, rules)?;
    }
    bump_sequence(head);
    stamp(head, now);
    Ok(())
}

fn tail_event(head: &Node, when: &When, uid: &str, cut_key: &str) -> Result<Node> {
    let zone = when.zone_name();
    let seconds = duration_seconds(head, &start_of(head)?);
    let mut tail = head.clone();
    for name in ["RRULE", "EXDATE", "SEQUENCE", "RECURRENCE-ID"] {
        tail.remove(name);
    }
    tail.replace(Prop::new("UID", &[], uid));
    tail.replace(when.prop("DTSTART"));
    if tail.get("DURATION").is_none() && (seconds > 0 || when.is_date()) {
        let end = if when.is_date() {
            When::Date(when.local().date() + Duration::seconds(seconds.max(86_400)))
        } else {
            when.with_local(when.local() + Duration::seconds(seconds))
        };
        tail.replace(end.prop("DTEND"));
    }
    let moved: Vec<(String, Prop)> = head
        .all("EXDATE")
        .flat_map(|prop| exdate_keys_of(prop, zone.as_deref()))
        .filter(|(key, _)| key.as_str() >= cut_key)
        .collect();
    for (_, prop) in moved {
        tail.push(prop);
    }
    Ok(tail)
}

fn tail_rules(
    head: &Node,
    when: &When,
    given: Option<&[RecurrenceRule]>,
) -> Result<Vec<RecurrenceRule>> {
    let prior = occurrences_before(head, when.instant());
    let mut rules = match given {
        Some(given) => given.to_vec(),
        None => current_rules(head)?,
    };
    for rule in &mut rules {
        rule.count = rule.count.map(|count| {
            u32::try_from(usize::try_from(count).unwrap_or(0).saturating_sub(prior))
                .unwrap_or(1)
                .max(1)
        });
    }
    Ok(rules)
}

fn carried_overrides(root: &Node, zone: Option<&str>, uid: &str, cut_key: &str) -> Vec<Item> {
    root.nodes()
        .filter(|node| node.name == "VEVENT" && node.get("RECURRENCE-ID").is_some())
        .filter(|node| {
            node.get("RECURRENCE-ID")
                .and_then(|prop| When::parse(prop).ok())
                .is_some_and(|found| key_of(&found, zone).as_str() >= cut_key)
        })
        .map(|node| {
            let mut copy = node.clone();
            copy.replace(Prop::new("UID", &[], uid));
            Item::Node(copy)
        })
        .collect()
}

fn split_tail(
    root: &Node,
    head: &Node,
    when: &When,
    edit: &Edit<'_>,
    uid: &str,
    cut_key: &str,
    now: NaiveDateTime,
) -> Result<Node> {
    let rules = tail_rules(head, when, edit.rules)?;
    let mut tail_root = Node::new("VCALENDAR");
    tail_root.items = root
        .items
        .iter()
        .filter(|item| {
            matches!(item, Item::Prop(_))
                || matches!(item, Item::Node(node) if node.name != "VEVENT")
        })
        .cloned()
        .collect();
    tail_root
        .items
        .push(Item::Node(tail_event(head, when, uid, cut_key)?));
    if edit.patch.start.is_none() {
        let zone = when.zone_name();
        tail_root
            .items
            .extend(carried_overrides(root, zone.as_deref(), uid, cut_key));
    }
    let tail_edit = Edit {
        scope: Scope::All,
        recurrence_id: edit.recurrence_id,
        patch: edit.patch,
        rules: Some(&rules),
    };
    edit_all(&mut tail_root, &tail_edit, now)?;
    Ok(tail_root)
}

pub fn apply(root: Node, edit: &Edit<'_>, new_uid: &str, now: NaiveDateTime) -> Result<Outcome> {
    let mut root = root;
    let recurring = is_recurring(master(&root)?);
    let Some(rid) = edit.recurrence_id.filter(|_| recurring) else {
        edit_all(
            &mut root,
            &Edit {
                scope: Scope::All,
                recurrence_id: None,
                ..*edit
            },
            now,
        )?;
        return Ok(Outcome {
            head: Some(root),
            tail: None,
        });
    };
    match edit.scope {
        Scope::All => edit_all(&mut root, edit, now)?,
        Scope::This => edit_this(&mut root, rid, edit.patch, now)?,
        Scope::Following => {
            let Some((when, key, zone)) = split_context(&root, rid)? else {
                edit_all(
                    &mut root,
                    &Edit {
                        scope: Scope::All,
                        ..*edit
                    },
                    now,
                )?;
                return Ok(Outcome {
                    head: Some(root),
                    tail: None,
                });
            };
            let head_copy = master(&root)?.clone();
            let tail = split_tail(&root, &head_copy, &when, edit, new_uid, &key, now)?;
            drop_overrides_from(&mut root, zone.as_deref(), &key);
            let head = master_mut(&mut root)?;
            cut_head(head, &when, zone.as_deref(), &key)?;
            bump_sequence(head);
            stamp(head, now);
            return Ok(Outcome {
                head: Some(root),
                tail: Some(tail),
            });
        }
    }
    Ok(Outcome {
        head: Some(root),
        tail: None,
    })
}

pub fn remove(
    root: Node,
    scope: Scope,
    recurrence_id: Option<&str>,
    now: NaiveDateTime,
) -> Result<Option<Node>> {
    let mut root = root;
    let recurring = is_recurring(master(&root)?);
    let Some(rid) = recurrence_id.filter(|_| recurring && scope != Scope::All) else {
        return Ok(None);
    };
    let (base, zone) = {
        let head = master(&root)?;
        let base = start_of(head)?;
        let zone = base.zone_name();
        (base, zone)
    };
    let when = occurrence_when(&base, rid)?;
    let key = key_of(&when, zone.as_deref());
    if scope == Scope::Following {
        let Some((when, key, zone)) = split_context(&root, rid)? else {
            return Ok(None);
        };
        drop_overrides_from(&mut root, zone.as_deref(), &key);
        let head = master_mut(&mut root)?;
        cut_head(head, &when, zone.as_deref(), &key)?;
        bump_sequence(head);
        stamp(head, now);
        return Ok(Some(root));
    }
    root.items.retain(|item| !matches!(item, Item::Node(node) if node.name == "VEVENT" && matching_key(node, &key, zone.as_deref())));
    let head = master_mut(&mut root)?;
    let mut exdate = when.prop("EXDATE");
    exdate
        .params
        .retain(|(name, _)| name != "VALUE" || when.is_date());
    rewrite_exdates(
        head,
        zone.as_deref(),
        |found| found != key,
        Some((key.clone(), exdate)),
    );
    bump_sequence(head);
    stamp(head, now);
    Ok(Some(root))
}
