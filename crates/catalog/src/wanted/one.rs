use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{
    PlannedAction, PlannedApp, PlannedChange, PlannedMark, PlannedPart, StorePermission, WantedApp,
};
use acloud_apps::settings::SettingChange;
use acloud_apps::{ComponentEdge, ComponentSubscription, InstalledComponent, more_by_itself};
use acloud_plugins::{PluginManifest, unversioned};

use super::found::Candidate;
use super::settings_of::{changed_settings, changes, wanted_settings};
use super::{Now, names, wires};
use crate::events::event_title;

type Titles = BTreeMap<(String, String), String>;

pub(super) struct Checked {
    pub(super) candidate: Candidate,
    pub(super) permissions: BTreeSet<StorePermission>,
    pub(super) edges: Vec<ComponentEdge>,
    pub(super) events: Vec<ComponentSubscription>,
    pub(super) settings: Vec<SettingChange>,
    pub(super) is_wanted_on: bool,
    pub(super) plan: PlannedApp,
}

pub(super) fn note<T: Default>(problems: &mut Vec<String>, wrong: Vec<String>) -> T {
    problems.extend(wrong);
    T::default()
}

fn told_withdrawn(now: &Now, row: &InstalledComponent, wanted: &str) -> Option<String> {
    let stays = row.version == wanted && now.standing.is_withdrawn(row);
    stays.then(|| format!("Its source withdrew version {wanted}. Take another version."))
}

pub(super) fn one(
    now: &Now,
    wanted: &WantedApp,
    candidate: Candidate,
    used: wires::Used,
) -> Result<Checked, Vec<String>> {
    let manifest = &candidate.manifest;
    let active = now.standing.active().find(|row| row.plugin == candidate.id);
    let before = active.map(|row| row.version.as_str());
    let mut problems = Vec::new();
    let permissions = names::permissions(manifest, &wanted.permissions, before)
        .unwrap_or_else(|wrong| note(&mut problems, wrong));
    let heard = names::events(&candidate, &wanted.events).unwrap_or_else(|wrong| {
        problems.extend(wrong);
        names::Heard {
            wanted: Vec::new(),
            open: Vec::new(),
        }
    });
    let kept = wanted_settings(manifest, &wanted.settings)
        .unwrap_or_else(|wrong| note(&mut problems, wrong));
    if !problems.is_empty() {
        return Err(problems);
    }
    let entered = now.entered.get(&candidate.id);
    let earlier: Option<PluginManifest> =
        active.and_then(|row| serde_json::from_value(row.manifest.clone()).ok());
    let (settings, mut changes) = changes(manifest, entered, &kept);
    let renamed = earlier.map(|earlier| changed_settings(&earlier, manifest));
    let mut notes: Vec<String> = renamed.into_iter().flatten().collect();
    notes.extend(active.and_then(|row| told_withdrawn(now, row, &manifest.version)));
    notes.extend(left_open("It could also use", &used.open));
    notes.extend(left_open("It could also listen to", &heard.open));
    let checked = Checked {
        plan: PlannedApp {
            app: candidate.id.clone(),
            name: manifest.name.clone(),
            source: candidate.source.clone(),
            action: PlannedAction::Nothing,
            from: before.map(str::to_owned),
            to: Some(manifest.version.clone()),
            digest: Some(candidate.digest.clone()),
            changes: Vec::new(),
            notes,
        },
        permissions,
        edges: used.edges,
        events: heard.wanted,
        settings,
        is_wanted_on: wanted.enabled,
        candidate,
    };
    let mut all = differences(now, &checked, &used.titles);
    all.append(&mut changes);
    let action = match active {
        None => PlannedAction::Install,
        Some(row) if row.digest != checked.candidate.digest => PlannedAction::Update,
        Some(_) if all.is_empty() => PlannedAction::Nothing,
        Some(_) => PlannedAction::Change,
    };
    let plan = PlannedApp {
        action,
        changes: all,
        ..checked.plan
    };
    Ok(Checked { plan, ..checked })
}

fn left_open(could: &str, names: &[String]) -> Option<String> {
    (!names.is_empty()).then(|| format!("{could}: {}.", names.join(", ")))
}

fn uses(edges: &[ComponentEdge], app: &str, digest: Option<&str>) -> BTreeSet<(String, String)> {
    let own = edges.iter().filter(|edge| {
        edge.consumer == app && digest.is_none_or(|digest| edge.consumer_digest == digest)
    });
    own.map(|edge| (edge.interface.clone(), edge.provider.clone()))
        .collect()
}

fn event_name(one: &ComponentSubscription) -> String {
    format!("{}/{}", one.source, one.name)
}

fn titled(event: &ComponentSubscription) -> (String, String) {
    let name = event_name(event);
    let says = format!("{} ({name})", event_title(event, "en"));
    (name, says)
}

fn listens<'a>(now: &'a Now, app: &'a str) -> impl Iterator<Item = &'a ComponentSubscription> + 'a {
    let all = now.standing.subscriptions.iter();
    all.filter(move |one| one.consumer == app && one.approved)
}

fn active_digest<'a>(now: &'a Now, app: &str) -> Option<&'a str> {
    let row = now.standing.active().find(|row| row.plugin == app);
    row.map(|row| row.digest.as_str())
}

fn permission_names(permissions: impl Iterator<Item = StorePermission>) -> Told {
    permissions
        .map(|one| (names::permission_name(&one), names::says(&one)))
        .collect()
}

fn granted(now: &Now, app: &str) -> Told {
    let own = now.granted.iter().filter(|one| one.plugin == app);
    permission_names(own.map(|one| StorePermission {
        capability: one.capability.clone(),
        resource: Some(one.resource.clone()).filter(|resource| !resource.is_empty()),
    }))
}

pub(super) fn needs_install(now: &Now, one: &Checked) -> bool {
    let app = &one.candidate.id;
    let digest = one.candidate.digest.as_str();
    let heard: BTreeSet<String> = listens(now, app).map(event_name).collect();
    active_digest(now, app) != Some(digest)
        || !one.permissions.iter().all(|wanted| now.holds(app, wanted))
        || uses(&now.approved, app, Some(digest)) != uses(&one.edges, app, None)
        || heard != one.events.iter().map(event_name).collect()
}

type Told = BTreeMap<String, String>;

fn compared(part: PlannedPart, before: &Told, after: &Told) -> Vec<PlannedChange> {
    let new = after.iter().filter(|(name, _)| !before.contains_key(*name));
    let new = new.map(|(name, says)| {
        PlannedChange::new((PlannedMark::Add, part), name, says).widening(true)
    });
    let gone = before.iter().filter(|(name, _)| !after.contains_key(*name));
    let gone = gone.map(|(name, says)| PlannedChange::new((PlannedMark::Remove, part), name, says));
    new.chain(gone).collect()
}

fn connections(now: &Now, uses: BTreeSet<(String, String)>, titles: &Titles) -> Told {
    let told = uses.into_iter().map(|(interface, provider)| {
        let interface = unversioned(&interface).to_owned();
        let row = now.standing.active().find(|row| row.plugin == provider);
        let known = || wires::offers_of(row?).remove(&interface);
        let key = (interface.clone(), provider);
        let title = titles.get(&key).cloned().or_else(known);
        let title = title.filter(|title| !title.is_empty());
        let title = title.unwrap_or_else(|| "Work together with it".to_owned());
        let provider = key.1;
        let says = format!("{title} (from {provider})");
        (format!("{provider} {interface}"), says)
    });
    told.collect()
}

fn itself(now: &Now, one: &Checked) -> Vec<PlannedChange> {
    let app = one.candidate.id.as_str();
    let active = now.standing.active().find(|row| row.plugin == app);
    if active.is_some_and(|row| row.digest == one.candidate.digest) {
        return Vec::new();
    }
    let Ok(manifest) = serde_json::to_value(&one.candidate.manifest) else {
        return Vec::new();
    };
    let wider = more_by_itself(active.map(|row| &row.manifest), &manifest);
    wider
        .map(|(section, says)| {
            let says = format!("{says} ({section})");
            PlannedChange::new((PlannedMark::Add, PlannedPart::Itself), section, says)
                .widening(true)
        })
        .collect()
}

fn switched(mark: PlannedMark, says: &str) -> PlannedChange {
    PlannedChange::new((mark, PlannedPart::Switch), "enabled", says)
}

fn differences(now: &Now, one: &Checked, titles: &Titles) -> Vec<PlannedChange> {
    let app = one.candidate.id.as_str();
    let digest = active_digest(now, app);
    let permissions = permission_names(one.permissions.iter().cloned());
    let mut found = compared(PlannedPart::Permission, &granted(now, app), &permissions);
    let before = digest.map(|digest| uses(&now.approved, app, Some(digest)));
    found.extend(compared(
        PlannedPart::Connection,
        &connections(now, before.unwrap_or_default(), titles),
        &connections(now, uses(&one.edges, app, None), titles),
    ));
    found.extend(compared(
        PlannedPart::Event,
        &listens(now, app).map(titled).collect(),
        &one.events.iter().map(titled).collect(),
    ));
    found.extend(itself(now, one));
    let is_on = now.standing.app(app).is_some_and(|record| record.enabled);
    match (is_on, one.is_wanted_on) {
        (false, true) if digest.is_some() => {
            found.push(switched(PlannedMark::Add, "switched on"));
        }
        (true, false) => found.push(switched(PlannedMark::Remove, "switched off")),
        (false, false) if digest.is_none() => {
            found.push(switched(PlannedMark::Remove, "installed switched off"));
        }
        _ => {}
    }
    found
}
