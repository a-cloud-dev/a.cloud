use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{StorePermission, WantedApp, WantedPool, WantedSource, WantedState};
use acloud_apps::pools::{Pool, pools};
use acloud_apps::registries::without_secrets;
use acloud_apps::{
    ComponentEdge, ComponentGrantRecord, DEFAULT_COMPONENT_SCOPE, InstalledComponent, approved,
    granted, registries, settings,
};
use acloud_base::{Db, Result};
use acloud_people::By;
use acloud_people::managers::Ability;
use acloud_plugins::PluginManifest;
use serde_json::Value;

use super::names::permission_name;
use crate::standing::Standing;

struct Kept {
    standing: Standing,
    pools: Vec<Pool>,
    granted: Vec<ComponentGrantRecord>,
    approved: Vec<ComponentEdge>,
    entered: BTreeMap<String, BTreeMap<String, Value>>,
}

impl Kept {
    fn place_of(&self, app: &str) -> Option<String> {
        let mut pools = self.pools.iter();
        let pool = pools.find(|pool| pool.apps.iter().any(|one| one == app));
        pool.map(|pool| pool.name.clone())
    }

    fn pools(&self, apps: &BTreeMap<String, WantedApp>, shows_all: bool) -> Vec<&Pool> {
        let is_used = |pool: &str| {
            let mut apps = apps.values();
            apps.any(|app| app.pool.as_deref() == Some(pool))
        };
        let pools = self.pools.iter();
        let pools = pools.filter(|pool| shows_all || is_used(&pool.name));
        pools.collect()
    }

    fn permissions(&self, app: &str) -> Vec<String> {
        let own = self.granted.iter().filter(|one| one.plugin == app);
        own.map(|one| {
            permission_name(&StorePermission {
                capability: one.capability.clone(),
                resource: Some(one.resource.clone()).filter(|resource| !resource.is_empty()),
            })
        })
        .collect()
    }

    fn wanted(&self, row: &InstalledComponent, manifest: &PluginManifest) -> WantedApp {
        let app = row.plugin.as_str();
        let record = self.standing.app(app);
        let used = self.approved.iter();
        let used = used.filter(|edge| edge.consumer == app && edge.consumer_digest == row.digest);
        let connections: BTreeSet<String> = used.map(|edge| edge.provider.clone()).collect();
        let heard = self.standing.subscriptions.iter();
        let heard = heard.filter(|one| one.consumer == app && one.approved);
        let settings = self
            .entered
            .get(app)
            .cloned()
            .unwrap_or_default()
            .into_iter();
        let offered = |name: &String| manifest.config.instance.contains_key(name);
        WantedApp {
            version: row.version.clone(),
            source: record.and_then(|record| record.source_registry_id.clone()),
            enabled: record.is_some_and(|record| record.enabled),
            permissions: self.permissions(app),
            connections: connections.into_iter().collect(),
            events: heard
                .map(|one| format!("{}/{}", one.source, one.name))
                .collect(),
            settings: settings.filter(|(name, _)| offered(name)).collect(),
            secrets: BTreeMap::new(),
            servers: Vec::new(),
            pool: self.place_of(app),
            most: None,
        }
    }
}

pub async fn present(
    db: &Db,
    by: &By<'_>,
    set: &str,
) -> Result<(WantedState, BTreeMap<String, PluginManifest>)> {
    let mut tx = db.begin();
    let c = tx.conn().await?;
    let reach = by.managing(c, Ability::ReadApps).await?.reach;
    let reached = |app: &str| reach.as_ref().is_none_or(|reach| reach.reaches(app));
    let sources = registries::list(c).await?;
    let shows_all = reach
        .as_ref()
        .is_none_or(|reach| reach.may(Ability::WritePools));
    let kept = Kept {
        pools: pools(c).await?,
        granted: granted(c, DEFAULT_COMPONENT_SCOPE).await?,
        approved: approved(c, DEFAULT_COMPONENT_SCOPE).await?,
        entered: settings::entered(c, DEFAULT_COMPONENT_SCOPE).await?,
        standing: Standing::read(&mut tx).await?,
    };
    let (mut apps, mut manifests) = (BTreeMap::new(), BTreeMap::new());
    for row in kept.standing.active().filter(|row| reached(&row.plugin)) {
        let Ok(manifest) = serde_json::from_value::<PluginManifest>(row.manifest.clone()) else {
            continue;
        };
        apps.insert(row.plugin.clone(), kept.wanted(row, &manifest));
        manifests.insert(row.plugin.clone(), manifest);
    }
    let named: BTreeSet<&String> = apps
        .values()
        .filter_map(|app| app.source.as_ref())
        .collect();
    let sources = sources.into_iter().filter(|one| named.contains(&one.id));
    let sources = sources.map(|one| {
        let source = WantedSource {
            name: one.name,
            url: without_secrets(&one.url),
            public_key: one.public_key_ed25519,
        };
        (one.id, source)
    });
    let pools = kept.pools(&apps, shows_all).into_iter().map(|pool| {
        let servers = u32::try_from(pool.servers).unwrap_or_default();
        (pool.name.clone(), WantedPool { servers })
    });
    let state = WantedState {
        pools: pools.collect(),
        set: set.to_owned(),
        sources: sources.collect(),
        apps,
        ..WantedState::default()
    };
    Ok((state, manifests))
}
