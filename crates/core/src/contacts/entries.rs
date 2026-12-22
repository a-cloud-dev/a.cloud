use super::model::{Address, LabeledValue};
use super::write::{bad, join_parts};
use crate::Result;
use acloud_ical::card::{self, Groups, base_name, group_labels, group_of, label_in};
use acloud_ical::{Node, Prop, escape, unescape};

fn is_type_token(label: &str) -> bool {
    !label.is_empty()
        && label
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn next_group(node: &Node) -> String {
    let used: Vec<String> = node.props().filter_map(group_of).collect();
    (1..)
        .map(|number| format!("item{number}"))
        .find(|name| !used.contains(name))
        .unwrap_or_default()
}

fn wrapped(label: &str) -> String {
    match label.to_lowercase().as_str() {
        "anniversary" => "_$!<Anniversary>!$_".to_owned(),
        "other" => "_$!<Other>!$_".to_owned(),
        _ => escape(label),
    }
}

fn push_labeled(node: &mut Node, name: &str, value: &str, label: &str, as_group: bool) {
    if as_group {
        let group = next_group(node);
        node.push(Prop::new(&format!("{group}.{name}"), &[], value));
        node.push(Prop::new(
            &format!("{group}.X-ABLabel"),
            &[],
            &wrapped(label),
        ));
        return;
    }
    let prop = Prop::new(name, &[], value);
    node.push(if label.is_empty() || label == "other" {
        prop
    } else {
        prop.with_param("TYPE", label)
    });
}

fn push_entry(node: &mut Node, name: &str, entry: &LabeledValue) {
    let value = if name == "URL" {
        entry.value.replace(['\r', '\n'], "")
    } else {
        escape(&entry.value)
    };
    let as_group = !entry.label.is_empty() && !is_type_token(&entry.label);
    push_labeled(node, name, &value, &entry.label, as_group);
}

fn drop_orphan_labels(node: &mut Node) {
    let used: Vec<String> = node
        .props()
        .filter(|prop| base_name(prop) != "X-ABLABEL")
        .filter_map(group_of)
        .collect();
    node.retain_props(|prop| {
        base_name(prop) != "X-ABLABEL" || group_of(prop).is_some_and(|group| used.contains(&group))
    });
}

fn remove_unwanted<T: PartialEq>(
    node: &mut Node,
    names: &[&str],
    wanted: &[T],
    read: &dyn Fn(&Prop, &Groups) -> T,
) -> Vec<usize> {
    let groups = group_labels(node);
    let mut remaining: Vec<usize> = (0..wanted.len()).collect();
    node.retain_props(|prop| {
        if !names.contains(&base_name(prop)) {
            return true;
        }
        let current = read(prop, &groups);
        remaining
            .iter()
            .position(|index| wanted[*index] == current)
            .map(|position| remaining.remove(position))
            .is_some()
    });
    drop_orphan_labels(node);
    remaining
}

pub(super) fn sync_labeled(node: &mut Node, name: &str, wanted: &[LabeledValue]) {
    if card::labeled(node, name) == wanted {
        return;
    }
    let read = |prop: &Prop, groups: &Groups| LabeledValue {
        label: label_in(prop, groups),
        value: card::labeled_value(prop),
    };
    for index in remove_unwanted(node, &[name], wanted, &read) {
        push_entry(node, name, &wanted[index]);
    }
}

pub(super) fn sync_dates(node: &mut Node, wanted: &[LabeledValue]) -> Result<()> {
    for entry in wanted {
        check_day("dates", &entry.value)?;
    }
    if card::dates(node) == wanted {
        return Ok(());
    }
    let read = |prop: &Prop, groups: &Groups| LabeledValue {
        label: if base_name(prop) == "ANNIVERSARY" {
            "anniversary".to_owned()
        } else {
            label_in(prop, groups)
        },
        value: card::day_of(prop.value.trim()),
    };
    for index in remove_unwanted(node, &card::DATE_PROPS, wanted, &read) {
        let entry = &wanted[index];
        push_labeled(node, "X-ABDATE", &entry.value, &entry.label, true);
    }
    Ok(())
}

pub(super) fn sync_custom(node: &mut Node, wanted: &[LabeledValue]) {
    if card::custom(node) == wanted {
        return;
    }
    let read = |prop: &Prop, groups: &Groups| LabeledValue {
        label: label_in(prop, groups),
        value: unescape(&prop.value),
    };
    for index in remove_unwanted(node, &[card::CUSTOM_PROP], wanted, &read) {
        let entry = &wanted[index];
        push_labeled(
            node,
            card::CUSTOM_PROP,
            &escape(&entry.value),
            &entry.label,
            true,
        );
    }
}

fn address_prop(node: &mut Node, entry: &Address) {
    let value = format!(
        ";;{}",
        join_parts(&[
            &entry.street,
            &entry.locality,
            &entry.region,
            &entry.postal_code,
            &entry.country
        ])
    );
    let as_group = !entry.label.is_empty() && !is_type_token(&entry.label);
    push_labeled(node, "ADR", &value, &entry.label, as_group);
}

pub(super) fn sync_addresses(node: &mut Node, wanted: &[Address]) {
    if card::addresses(node) == wanted {
        return;
    }
    let read = |prop: &Prop, groups: &Groups| card::address_of(prop, groups);
    for index in remove_unwanted(node, &["ADR"], wanted, &read) {
        address_prop(node, &wanted[index]);
    }
}

fn check_day(field: &'static str, day: &str) -> Result<()> {
    let probe = day
        .strip_prefix("--")
        .map_or_else(|| day.to_owned(), |rest| format!("2000-{rest}"));
    chrono::NaiveDate::parse_from_str(&probe, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| bad(field, "use YYYY-MM-DD or --MM-DD"))
}
