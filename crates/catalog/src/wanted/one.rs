use std::collections::BTreeSet;

use acloud_api::{PlannedAction, PlannedApp, StorePermission, WantedApp};
use acloud_apps::settings::SettingChange;
use acloud_apps::{ComponentEdge, ComponentSubscription, InstalledComponent};
use acloud_plugins::PluginManifest;

use super::found::Candidate;
use super::settings_of::{changed_settings, changes, wanted_settings};
use super::{Now, names, wires};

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
    let mut all = differences(now, &checked);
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

fn listens(now: &Now, app: &str) -> BTreeSet<String> {
    let all = now.standing.subscriptions.iter();
    all.filter(|one| one.consumer == app && one.approved)
        .map(|one| format!("{}/{}", one.source, one.name))
        .collect()
}

fn active_digest<'a>(now: &'a Now, app: &str) -> Option<&'a str> {
    let row = now.standing.active().find(|row| row.plugin == app);
    row.map(|row| row.digest.as_str())
}

fn granted_names(now: &Now, app: &str) -> BTreeSet<String> {
    let own = now.granted.iter().filter(|one| one.plugin == app);
    own.map(|one| {
        names::permission_name(&StorePermission {
            capability: one.capability.clone(),
            resource: Some(one.resource.clone()).filter(|resource| !resource.is_empty()),
        })
    })
    .collect()
}

pub(super) fn needs_install(now: &Now, one: &Checked) -> bool {
    let app = &one.candidate.id;
    let digest = one.candidate.digest.as_str();
    let events: BTreeSet<String> = event_names(&one.events);
    active_digest(now, app) != Some(digest)
        || !one.permissions.iter().all(|wanted| now.holds(app, wanted))
        || uses(&now.approved, app, Some(digest)) != uses(&one.edges, app, None)
        || listens(now, app) != events
}

fn event_names(events: &[ComponentSubscription]) -> BTreeSet<String> {
    let names = events.iter();
    names
        .map(|one| format!("{}/{}", one.source, one.name))
        .collect()
}

fn compared(what: &str, before: &BTreeSet<String>, after: &BTreeSet<String>) -> Vec<String> {
    let new = after
        .difference(before)
        .map(|name| format!("+ {what} {name}"));
    let gone = before
        .difference(after)
        .map(|name| format!("- {what} {name}"));
    new.chain(gone).collect()
}

fn differences(now: &Now, one: &Checked) -> Vec<String> {
    let app = one.candidate.id.as_str();
    let digest = active_digest(now, app);
    let names = |edges: BTreeSet<(String, String)>| -> BTreeSet<String> {
        edges.into_iter().map(|(_, provider)| provider).collect()
    };
    let permissions = one.permissions.iter().map(names::permission_name).collect();
    let mut found = compared("permission", &granted_names(now, app), &permissions);
    let before = digest.map(|digest| uses(&now.approved, app, Some(digest)));
    let before = names(before.unwrap_or_default());
    found.extend(compared(
        "connection",
        &before,
        &names(uses(&one.edges, app, None)),
    ));
    found.extend(compared(
        "event",
        &listens(now, app),
        &event_names(&one.events),
    ));
    let is_on = now.standing.app(app).is_some_and(|record| record.enabled);
    match (is_on, one.is_wanted_on) {
        (false, true) if digest.is_some() => found.push("switched on".to_owned()),
        (true, false) => found.push("switched off".to_owned()),
        (false, false) if digest.is_none() => found.push("installed switched off".to_owned()),
        _ => {}
    }
    found
}
