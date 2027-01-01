use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{
    PlannedAction, PlannedApp, PlannedChange, PlannedMark, PlannedPart, StorePermission,
    WantedState,
};
use acloud_apps::pools::{Pool, pools};
use acloud_apps::registry_token::{is_same_place, token_marks};
use acloud_apps::settings::{self, SettingChange};
use acloud_apps::{
    ComponentEdge, ComponentGrantRecord, DEFAULT_COMPONENT_SCOPE, Install, PluginRegistry,
    management, registries,
};
use acloud_people::By;
use acloud_people::managers::{Ability, Reach};
use acloud_plugins::PluginManifest;
use serde_json::Value;

mod found;
mod names;
mod offers;
mod one;
mod pools;
mod settings_of;
mod shelves;
mod state;
mod wires;

use found::{Candidate, Found, is_trusted, not_offered, require_held, sources};
pub use offers::offered_settings;
use one::{Checked, needs_install, note, one};
use pools::Places;
pub use pools::PlannedPools;
pub use settings_of::{changed_settings, wanted_settings};
use shelves::Shelves;
pub use shelves::manifest_of as manifest_of_version;
pub use state::present;

use super::At;
use super::admission::PackageError;
use super::agreed::Agreed;
use super::order::{again, order};
use super::standing::Standing;

#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("{}", .0.join(" "))]
    Wrong(Vec<String>),
    #[error("{0}")]
    NotAllowed(String),
    #[error(transparent)]
    Package(#[from] PackageError),
    #[error(transparent)]
    Core(#[from] acloud_base::Error),
}

pub struct Planned {
    pub revision: i64,
    pub sources: Vec<PluginRegistry>,
    pub added: Vec<String>,
    pub trusted: Vec<String>,
    pub installs: Vec<Install>,
    pub on: Vec<String>,
    pub off: Vec<String>,
    pub removed: Vec<String>,
    pub settings: Vec<(String, Vec<SettingChange>)>,
    pub manifests: BTreeMap<String, PluginManifest>,
    pub apps: Vec<PlannedApp>,
    pub pools: PlannedPools,
    pub notes: Vec<String>,
    pub skipped: Vec<String>,
}

struct Now {
    standing: Standing,
    registries: Vec<PluginRegistry>,
    trusted: Vec<String>,
    granted: Vec<ComponentGrantRecord>,
    approved: Vec<ComponentEdge>,
    entered: BTreeMap<String, BTreeMap<String, Value>>,
    in_set: BTreeSet<String>,
    pools: Vec<Pool>,
    reach: Reach,
    with_token: BTreeSet<String>,
}

impl Now {
    async fn read(at: &At<'_>, by: &By<'_>, wanted: &WantedState) -> Result<Self, PlanError> {
        let mut tx = at.db.begin();
        let c = tx.conn().await?;
        let reach = match by.managing(c, Ability::WriteApps).await {
            Ok(managing) => managing.reach,
            Err(acloud_base::Error::Forbidden) => {
                return Err(not_allowed(
                    "This key may not change apps (it lacks apps:write).",
                ));
            }
            Err(other) => return Err(other.into()),
        };
        let reach = reach.ok_or(acloud_base::Error::Forbidden)?;
        let beyond = wanted.apps.keys().filter(|app| !reach.reaches(app));
        let beyond: Vec<&str> = beyond.map(String::as_str).collect();
        if !beyond.is_empty() {
            return Err(not_allowed(&format!(
                "This key does not reach these apps of the file: {}.",
                beyond.join(", ")
            )));
        }
        let managed = management::managed(c).await?.into_values();
        let in_set = managed
            .filter(|one| one.manager == reach.manager && one.set_name == reach.set)
            .map(|one| one.app)
            .filter(|app| reach.reaches(app))
            .collect();
        let pools = pools(c).await?;
        let registries = registries::list(c).await?;
        let trusted = acloud_apps::trusted(c).await?;
        let granted = acloud_apps::granted(c, DEFAULT_COMPONENT_SCOPE).await?;
        let approved = acloud_apps::approved(c, DEFAULT_COMPONENT_SCOPE).await?;
        let entered = settings::entered(c, DEFAULT_COMPONENT_SCOPE).await?;
        let with_token = token_marks(c).await?.into_keys().collect();
        Ok(Self {
            standing: Standing::read(&mut tx).await?,
            registries,
            trusted,
            granted,
            approved,
            entered,
            in_set,
            pools,
            reach,
            with_token,
        })
    }

    fn lost_tokens(&self, changed: &[PluginRegistry]) -> Vec<String> {
        let loses = |moved: &&PluginRegistry| {
            let mut known = self.registries.iter();
            self.with_token.contains(&moved.id)
                && known.any(|one| one.id == moved.id && !is_same_place(&one.url, &moved.url))
        };
        let told = |moved: &PluginRegistry| {
            format!(
                "The source {} moves to another host. Its read token is deleted. \
                 An administrator has to enter one for the new place if it needs one.",
                moved.id
            )
        };
        changed.iter().filter(loses).map(told).collect()
    }

    fn sees(&self, consumer: &str, app: &str) -> bool {
        let is_used = |edge: &ComponentEdge| edge.consumer == consumer && edge.provider == app;
        self.reach.reaches(app) || self.approved.iter().any(is_used)
    }

    fn holds(&self, app: &str, permission: &StorePermission) -> bool {
        self.granted.iter().any(|one| {
            one.plugin == app
                && one.capability == permission.capability
                && one.resource == permission.resource.clone().unwrap_or_default()
        })
    }
}

fn not_allowed(sentence: &str) -> PlanError {
    PlanError::NotAllowed(format!("{sentence} An administrator has to do this."))
}

pub async fn plan_set(
    at: &At<'_>,
    by: &By<'_>,
    wanted: &WantedState,
) -> Result<Planned, PlanError> {
    let problems = not_offered(wanted);
    if !problems.is_empty() {
        return Err(PlanError::Wrong(problems));
    }
    let now = Now::read(at, by, wanted).await?;
    let may_change_sources = now.reach.may(Ability::WriteSources);
    if !may_change_sources {
        require_held(&now.registries, &now.trusted, wanted)?;
    }
    let places = Places::new(&now, wanted);
    places.require_held()?;
    let mut found = sources(now.registries.clone(), &wanted.sources).map_err(PlanError::Wrong)?;
    if !may_change_sources {
        found.notes.clear();
    }
    found.notes.extend(now.lost_tokens(&found.changed));
    let trusted = wanted.sources.iter();
    let trusted = trusted.filter(|(_, one)| !is_trusted(&now.trusted, &one.public_key));
    let trusted = trusted.map(|(id, _)| id.clone()).collect();
    let is_known = |one: &PluginRegistry| now.registries.iter().any(|known| known.id == one.id);
    let added = found.changed.iter().filter(|one| !is_known(one));
    let added = added.map(|one| one.id.clone()).collect();
    let mut shelves = Shelves::new(at, &found.all, may_change_sources);
    let (mut candidates, mut problems) = (Vec::new(), Vec::new());
    for (id, app) in &wanted.apps {
        match shelves.candidate(&now.standing, (id, app)).await {
            Ok(candidate) => candidates.push(candidate),
            Err(PlanError::Wrong(more)) => problems.extend(more),
            Err(other) => return Err(other),
        }
    }
    if !problems.is_empty() {
        return Err(PlanError::Wrong(problems));
    }
    let left = now
        .in_set
        .iter()
        .filter(|app| !wanted.apps.contains_key(*app));
    let left: BTreeSet<String> = left.cloned().collect();
    let planned = Planned {
        revision: now.standing.revision,
        added,
        sources: found.changed,
        trusted,
        installs: Vec::new(),
        on: Vec::new(),
        off: Vec::new(),
        removed: Vec::new(),
        settings: Vec::new(),
        manifests: BTreeMap::new(),
        apps: Vec::new(),
        pools: PlannedPools::default(),
        notes: found.notes,
        skipped: shelves.into_skipped(),
    };
    let mut planned = with_apps(at, (&now, wanted), (candidates, left), planned).await?;
    places.plan(&mut planned)?;
    Ok(planned)
}

async fn with_apps(
    at: &At<'_>,
    (now, wanted): (&Now, &WantedState),
    (candidates, left): (Vec<Candidate>, BTreeSet<String>),
    mut planned: Planned,
) -> Result<Planned, PlanError> {
    let gone = if wanted.remove {
        left.clone()
    } else {
        BTreeSet::new()
    };
    let (others, checked) = checked(now, wanted, candidates, &gone)?;
    let mut edges = others;
    edges.extend(checked.iter().flat_map(|one| one.edges.clone()));
    for one in checked {
        let app = one.candidate.id.clone();
        planned
            .manifests
            .insert(app.clone(), one.candidate.manifest.clone());
        let is_on = now.standing.app(&app).is_some_and(|record| record.enabled);
        if one.plan.action != PlannedAction::Nothing && needs_install(now, &one) {
            if !one.is_wanted_on {
                planned.off.push(app.clone());
            }
        } else if is_on && !one.is_wanted_on {
            planned.off.push(app.clone());
        } else if !is_on && one.is_wanted_on {
            planned.on.push(app.clone());
        }
        if !one.settings.is_empty() {
            planned.settings.push((app.clone(), one.settings.clone()));
        }
        planned.apps.push(one.plan.clone());
        if needs_install(now, &one) {
            let own = edges
                .iter()
                .filter(|edge| edge.consumer == app || edge.provider == app);
            let own = own.cloned().collect();
            planned
                .installs
                .push(ordered(at, one, own, planned.revision).await?);
        }
    }
    for app in left {
        if wanted.remove {
            planned.apps.push(removal(now, &app));
            planned.removed.push(app);
        } else {
            planned.notes.push(format!(
                "{app} is in the set but not in the file. It stays as it is. Apply with --remove to take it away; its data stays."
            ));
        }
    }
    Ok(planned)
}

fn removal(now: &Now, app: &str) -> PlannedApp {
    let row = now.standing.active().find(|row| row.plugin == app);
    let record = now.standing.app(app);
    PlannedApp {
        app: app.to_owned(),
        name: now.standing.name_of(app, None, "en"),
        source: record.and_then(|record| record.source_registry_id.clone()),
        action: PlannedAction::Remove,
        from: row.map(|row| row.version.clone()),
        to: None,
        digest: None,
        changes: vec![PlannedChange::new(
            (PlannedMark::Remove, PlannedPart::Switch),
            "enabled",
            "switched off and removed, its data stays",
        )],
        notes: Vec::new(),
    }
}

type AllChecked = (Vec<ComponentEdge>, Vec<Checked>);

fn checked(
    now: &Now,
    wanted: &WantedState,
    candidates: Vec<Candidate>,
    gone: &BTreeSet<String>,
) -> Result<AllChecked, PlanError> {
    let mut problems = Vec::new();
    let others =
        wires::of_others(now, &candidates, gone).unwrap_or_else(|wrong| note(&mut problems, wrong));
    let mut used = Vec::new();
    {
        let providers = wires::providers(&now.standing, &candidates, gone);
        for one in &candidates {
            let named = &wanted.apps[&one.id].connections;
            match wires::used((one, now), &providers, named) {
                Ok(found) => used.push(found),
                Err(wrong) => problems.extend(wrong),
            }
        }
    }
    if used.len() < candidates.len() {
        for one in &candidates {
            let app = &wanted.apps[&one.id];
            problems.extend(
                names::permissions(&one.manifest, &app.permissions, None)
                    .err()
                    .into_iter()
                    .flatten(),
            );
        }
        return Err(PlanError::Wrong(problems));
    }
    let mut all = Vec::new();
    for (candidate, used) in candidates.into_iter().zip(used) {
        let app = &wanted.apps[&candidate.id];
        match one(now, app, candidate, used) {
            Ok(checked) => all.push(checked),
            Err(wrong) => problems.extend(wrong),
        }
    }
    if problems.is_empty() {
        Ok((others, all))
    } else {
        Err(PlanError::Wrong(problems))
    }
}

async fn ordered(
    at: &At<'_>,
    one: Checked,
    edges: BTreeSet<ComponentEdge>,
    revision: i64,
) -> Result<Install, PlanError> {
    let agreed = Agreed {
        revision,
        permissions: one.permissions,
        connections: edges.into_iter().collect(),
        subscriptions: one.events,
    };
    match one.candidate.code {
        Found::New(offered, package) => Ok(order(&offered, *package, agreed)?),
        Found::Stored(row) => {
            let source = row.registry_id.clone();
            Ok(again(at.blobs, *row, source, agreed).await?)
        }
    }
}
