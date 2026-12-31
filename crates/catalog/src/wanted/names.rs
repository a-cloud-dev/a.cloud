use std::collections::{BTreeMap, BTreeSet};

use acloud_api::StorePermission;
use acloud_apps::ComponentSubscription;
use acloud_plugins::PluginManifest;

use super::Candidate;
use crate::permissions::{declared, described};

const PLATFORM: &str = "acloud:platform/";

pub(super) fn permission_name(permission: &StorePermission) -> String {
    let capability = &permission.capability;
    let short = capability.strip_prefix(PLATFORM).unwrap_or(capability);
    match &permission.resource {
        Some(resource) => format!("{short}:{resource}"),
        None => short.to_owned(),
    }
}

fn plain(name: &str) -> &str {
    name.strip_prefix(PLATFORM).unwrap_or(name)
}

pub(super) fn permissions(
    manifest: &PluginManifest,
    wanted: &[String],
    before: Option<&str>,
) -> Result<BTreeSet<StorePermission>, Vec<String>> {
    let asked = declared(manifest);
    let named: BTreeSet<&str> = wanted.iter().map(|name| plain(name)).collect();
    let by_name: BTreeMap<String, &StorePermission> = asked
        .iter()
        .map(|one| (permission_name(one), one))
        .collect();
    let (app, version) = (&manifest.name, &manifest.version);
    let missing = by_name
        .iter()
        .filter(|(name, _)| !named.contains(name.as_str()));
    let missing = missing.map(|(_, permission)| {
        let or_stay = before
            .filter(|before| before != version)
            .map(|before| format!(", or stay on {before}"));
        format!(
            "{app} {version} also asks for: {}. Add it to permissions{}.",
            says(permission),
            or_stay.unwrap_or_default()
        )
    });
    let strange = named.iter().filter(|name| !by_name.contains_key(**name));
    let strange = strange.map(|name| {
        format!("{app} {version} does not ask for the permission {name}. Take it out.")
    });
    let wrong: Vec<String> = missing.chain(strange).collect();
    if wrong.is_empty() {
        Ok(asked)
    } else {
        Err(wrong)
    }
}

pub(super) fn says(permission: &StorePermission) -> String {
    let title = described([permission.clone()], "en");
    let title = title.first().map_or("", |view| view.title.as_str());
    format!("{title} ({})", permission_name(permission))
}

pub(super) struct Heard {
    pub(super) wanted: Vec<ComponentSubscription>,
    pub(super) open: Vec<String>,
}

pub(super) fn events(candidate: &Candidate, wanted: &[String]) -> Result<Heard, Vec<String>> {
    let manifest = &candidate.manifest;
    let known: BTreeMap<String, _> = manifest
        .subscriptions
        .iter()
        .map(|one| (format!("{}/{}", one.source, one.name), one))
        .collect();
    let strange = wanted.iter().filter(|name| !known.contains_key(*name));
    let wrong: Vec<String> = strange
        .map(|name| {
            let names: Vec<&str> = known.keys().map(String::as_str).collect();
            let has = if names.is_empty() {
                "It listens to none.".to_owned()
            } else {
                format!("It has: {}.", names.join(", "))
            };
            let (app, version) = (&manifest.name, &manifest.version);
            format!("{app} {version} does not listen to the event {name}. {has}")
        })
        .collect();
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let (named, open): (Vec<_>, Vec<_>) = known
        .into_iter()
        .partition(|(name, _)| wanted.contains(name));
    let wanted = named.into_iter().map(|(_, one)| ComponentSubscription {
        consumer: candidate.id.clone(),
        consumer_digest: candidate.digest.clone(),
        source: one.source.clone(),
        name: one.name.clone(),
        approved: true,
        text: None,
        sender: None,
        undeclared: false,
    });
    Ok(Heard {
        wanted: wanted.collect(),
        open: open.into_iter().map(|(name, _)| name).collect(),
    })
}
