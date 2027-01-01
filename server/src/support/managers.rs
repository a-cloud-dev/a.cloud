use std::collections::BTreeMap;

use acloud_api::{
    AppManagementView, EndedManagement, ManagedKind, ManagedThing, ManagementStopView,
    ManagementView, ManagerAbility, ManagerKeyState, ManagerKeyView, ManagerView, RunningSet,
    StopLeftBehind,
};
use acloud_apps::management::{Ended, Kind, ended_managements, managed, managed_sources};
use acloud_apps::one_managed::{Holder, one_managed};
use acloud_apps::pools::pools;
use acloud_apps::stopped::{LeftBehind, Stopped, WHOLE_APP, stops_left_behind};
use acloud_apps::{Running, installed, registries, running_sets, shown_name_in};
use acloud_core::Cloud;
use acloud_people::managers::{Ability, KeyView, managers};
use axum::http::HeaderMap;
use serde_json::{Value, json};

use crate::http::Result;
use crate::support::language;

pub(crate) const fn ability_view(ability: Ability) -> ManagerAbility {
    match ability {
        Ability::ReadApps => ManagerAbility::ReadApps,
        Ability::WriteApps => ManagerAbility::WriteApps,
        Ability::ApproveApps => ManagerAbility::ApproveApps,
        Ability::WriteSources => ManagerAbility::WriteSources,
        Ability::WritePools => ManagerAbility::WritePools,
    }
}

fn state_of(key: &KeyView, now: i64) -> ManagerKeyState {
    match (key.ended_at, key.ended_why.as_deref()) {
        (Some(_), Some("revoked")) => ManagerKeyState::Revoked,
        (Some(_), Some("restore")) => ManagerKeyState::Restored,
        (Some(_), _) => ManagerKeyState::MakerLeft,
        (None, _) if key.expires_at <= now => ManagerKeyState::Expired,
        (None, _) => ManagerKeyState::Valid,
    }
}

fn key_view(key: KeyView, now: i64) -> ManagerKeyView {
    let abilities = key.abilities.iter();
    let abilities = abilities.filter_map(|one| one.parse::<Ability>().ok());
    ManagerKeyView {
        state: state_of(&key, now),
        abilities: abilities.map(ability_view).collect(),
        id: key.id,
        name: key.name,
        networks: key.networks,
        apps: key.apps.unwrap_or_default(),
        takes_over: key.takes_over,
        made_by: key.made_by,
        made_at: key.made_at,
        expires_at: key.expires_at,
        last_used_at: key.last_used_at,
        ended_at: key.ended_at,
    }
}

fn thing(id: &str, names: &BTreeMap<String, String>) -> ManagedThing {
    ManagedThing {
        id: id.to_owned(),
        name: names.get(id).cloned().unwrap_or_else(|| id.to_owned()),
    }
}

fn running_view(run: &Running) -> RunningSet {
    RunningSet {
        set: run.set.clone(),
        since: run.begun_at,
    }
}

fn stop_view(stop: Stopped) -> ManagementStopView {
    ManagementStopView {
        by: Some(stop.by).filter(|by| !by.is_empty()),
        at: stop.at,
        is_whole_app: stop.what == WHOLE_APP,
        what: stop.what,
        why: stop.why,
    }
}

fn left_behind(LeftBehind { app, stop }: LeftBehind) -> StopLeftBehind {
    StopLeftBehind {
        app,
        name: stop.name.clone(),
        stop: stop_view(stop),
    }
}

const fn kind_view(kind: Kind) -> ManagedKind {
    match kind {
        Kind::App => ManagedKind::App,
        Kind::Source => ManagedKind::Source,
        Kind::Pool => ManagedKind::Pool,
    }
}

fn ended_view(one: Ended, apps: &BTreeMap<String, String>) -> EndedManagement {
    let installed = apps.get(&one.id).filter(|_| one.kind == Kind::App);
    EndedManagement {
        name: installed.cloned().unwrap_or(one.name),
        id: one.id,
        kind: kind_view(one.kind),
        manager: one.manager,
        at: one.at,
    }
}

pub(crate) async fn managers_page(cloud: Cloud, headers: HeaderMap) -> Result<Value> {
    let own = cloud.instance.read().await?.language;
    let language = language::preferred(&headers, &own);
    let mut c = cloud.connection().await?;
    let now = acloud_base::secret::unix_now();
    let apps = installed(&mut c).await?;
    let apps: BTreeMap<String, String> = apps
        .into_iter()
        .map(|app| {
            let name = shown_name_in(&app.manifest_json, &language);
            (app.id.clone(), name.unwrap_or(&app.id).to_owned())
        })
        .collect();
    let sources = registries::list(&mut c).await?;
    let sources: BTreeMap<String, String> =
        sources.into_iter().map(|one| (one.id, one.name)).collect();
    let owned = managed(&mut c).await?;
    let held = managed_sources(&mut c).await?;
    let pools = pools(&mut c).await?;
    let running = running_sets(&mut c).await?;
    let all = managers(&mut c).await?.into_iter().map(|one| {
        let own = owned.values().filter(|app| app.manager == one.id);
        let from = held.iter().filter(|source| source.manager_id == one.id);
        let kept = pools
            .iter()
            .filter(|pool| pool.manager_id.as_ref() == Some(&one.id));
        let open = running.iter().filter(|run| run.manager == one.id);
        ManagerView {
            running: open.map(running_view).collect(),
            apps: own.map(|app| thing(&app.app, &apps)).collect(),
            pools: kept
                .map(|pool| thing(&pool.name, &BTreeMap::new()))
                .collect(),
            sources: from.map(|one| thing(&one.source_id, &sources)).collect(),
            keys: one.keys.into_iter().map(|key| key_view(key, now)).collect(),
            id: one.id,
        }
    });
    let all: Vec<ManagerView> = all.collect();
    let choices: Vec<ManagedThing> = apps.keys().map(|id| thing(id, &apps)).collect();
    let stops = stops_left_behind(&mut c).await?;
    let stops: Vec<StopLeftBehind> = stops.into_iter().map(left_behind).collect();
    let ended = ended_managements(&mut c).await?.into_iter();
    let ended: Vec<EndedManagement> = ended.map(|one| ended_view(one, &apps)).collect();
    Ok(json!({ "managers": all, "apps": choices, "stops": stops, "ended": ended }))
}

fn management_view(found: Holder, keys: &[KeyView]) -> ManagementView {
    let now = acloud_base::secret::unix_now();
    let is_valid = |key: &KeyView| state_of(key, now) == ManagerKeyState::Valid;
    ManagementView {
        has_key: keys.iter().any(is_valid),
        last_seen_at: keys.iter().filter_map(|key| key.last_used_at).max(),
        manager: found.manager,
        set: found.set,
        since: found.since,
    }
}

pub(crate) async fn app_management(cloud: &Cloud, app: &str) -> Result<AppManagementView> {
    let mut c = cloud.connection().await?;
    let found = one_managed(&mut c, app).await?;
    let managed = match found.holder {
        Some(holder) => {
            let all = managers(&mut c).await?;
            let own = all.into_iter().find(|one| one.id == holder.manager);
            Some(management_view(
                holder,
                &own.map(|one| one.keys).unwrap_or_default(),
            ))
        }
        None => None,
    };
    Ok(AppManagementView {
        managed,
        stop: found.stop.map(stop_view),
        ended: found.ended,
    })
}
