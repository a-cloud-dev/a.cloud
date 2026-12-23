use std::collections::BTreeSet;

use acloud_plugins::listing::localized;
use acloud_plugins::{ProvidesSection, unversioned};
use serde_json::Value;

pub(super) struct Meaning {
    pub(super) title: String,
    pub(super) hint: String,
    pub(super) is_changing: bool,
    pub(super) is_personal: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Partner<'a> {
    Provider(&'a str),
    Consumer(&'a str),
}

pub(super) fn provided(manifest: &Value, interface: &str) -> Option<ProvidesSection> {
    let sections = manifest.get("provides")?.as_array()?;
    sections
        .iter()
        .filter_map(|section| serde_json::from_value::<ProvidesSection>(section.clone()).ok())
        .find(|section| section.interface == unversioned(interface))
}

pub(super) fn meaning(
    provided: Option<&ProvidesSection>,
    partner: Partner<'_>,
    language: &str,
) -> Meaning {
    let is_german = language == "de";
    let Some(provided) = provided else {
        return undescribed(partner, is_german);
    };
    let text = localized(&provided.text, language, "");
    let hint = match (partner, is_german) {
        (Partner::Provider(name), true) => format!("Von {name}: {text}"),
        (Partner::Provider(name), false) => format!("From {name}: {text}"),
        (Partner::Consumer(name), true) => format!("Für {name}: {text}"),
        (Partner::Consumer(name), false) => format!("For {name}: {text}"),
    };
    Meaning {
        title: localized(&provided.title, language, "").to_owned(),
        hint,
        is_changing: !provided.changes.is_empty(),
        is_personal: provided.personal,
    }
}

fn undescribed(partner: Partner<'_>, is_german: bool) -> Meaning {
    let (Partner::Provider(name) | Partner::Consumer(name)) = partner;
    let (title, hint) = if is_german {
        (
            format!("Mit {name} zusammenarbeiten"),
            "Die beiden Apps rufen einander auf".to_owned(),
        )
    } else {
        (
            format!("Work together with {name}"),
            "The two apps call each other".to_owned(),
        )
    };
    Meaning {
        title,
        hint,
        is_changing: true,
        is_personal: false,
    }
}

pub(super) fn asks_for_more(
    before: Option<&ProvidesSection>,
    now: Option<&ProvidesSection>,
) -> bool {
    let Some(now) = now else {
        return false;
    };
    let Some(before) = before else {
        return true;
    };
    let known: BTreeSet<&String> = before.reads.iter().chain(&before.changes).collect();
    let is_unknown = |name: &String| !known.contains(name);
    (now.personal && !before.personal)
        || now.reads.iter().any(is_unknown)
        || now
            .changes
            .iter()
            .any(|name| !before.changes.contains(name))
}
