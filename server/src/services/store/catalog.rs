use std::collections::BTreeMap;

use acloud_apps::{
    DEFAULT_COMPONENT_SCOPE, INSTALLED_ARTWORK, InstalledPlugin, PluginArtwork, PluginRegistry,
    artwork, pages,
};
use acloud_core::Cloud;
use acloud_platform::config as settings;
use acloud_plugins::listing::Listing;
use acloud_plugins::manifest::require_component_runtime;
use acloud_plugins::{PluginManifest, RegistryIndex, RegistryPackageEntry};
use acloud_rights::is_known_capability;
use axum::http::HeaderMap;
use serde_json::Value;

use super::language;
use super::sync::owner;
use super::views::permissions_of;
use crate::services::component_runtime::ComponentRuntime;

pub(crate) struct Offered {
    pub(crate) registry: PluginRegistry,
    pub(crate) entry: RegistryPackageEntry,
}

pub(crate) struct App {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) category: String,
    pub(crate) publisher: String,
    pub(crate) version: String,
    pub(crate) listing: Listing,
    pub(crate) pictures: BTreeMap<String, String>,
    pub(crate) installed: Option<InstalledPlugin>,
    pub(crate) offered: Option<Offered>,
    pub(crate) has_page: bool,
    pub(crate) settings: BTreeMap<String, Value>,
    pub(crate) needs_update: bool,
}

impl App {
    pub(crate) fn manifest(&self) -> Option<PluginManifest> {
        self.installed.as_ref().and_then(manifest_of)
    }
}

pub(crate) struct Catalog {
    pub(crate) apps: Vec<App>,
    pub(crate) highlighted: Option<String>,
    pub(crate) unreachable: Vec<String>,
    pub(crate) language: String,
}

pub(crate) fn manifest_of(record: &InstalledPlugin) -> Option<PluginManifest> {
    serde_json::from_value(record.manifest_json.clone()).ok()
}

pub(crate) async fn load_for(
    cloud: &Cloud,
    runtime: &ComponentRuntime,
    headers: &HeaderMap,
) -> Result<Catalog, acloud_base::Error> {
    let mut found = load(cloud).await?;
    found.language = language::preferred(headers, &found.language);
    if let Ok(flight) = runtime.flight().await {
        let left_out = flight.left_out().await;
        for app in &mut found.apps {
            app.needs_update = left_out.contains(&app.id);
        }
    }
    Ok(found)
}

pub(crate) async fn load(cloud: &Cloud) -> Result<Catalog, acloud_base::Error> {
    let (records, mut registries, instance, kept, pages, mut entered) = tokio::try_join!(
        async { acloud_apps::installed(&mut *cloud.connection().await?).await },
        async { acloud_apps::registries::list(&mut *cloud.connection().await?).await },
        cloud.instance.read(),
        async { artwork::list(&mut *cloud.connection().await?, INSTALLED_ARTWORK).await },
        async { pages::list(&mut *cloud.connection().await?, DEFAULT_COMPONENT_SCOPE).await },
        async { settings::all(&mut *cloud.connection().await?, DEFAULT_COMPONENT_SCOPE).await },
    )?;
    registries.sort_by(|a, b| a.id.cmp(&b.id));
    let unreachable = registries
        .iter()
        .filter(|registry| registry.enabled)
        .filter(|registry| registry.needs_key() || !registry.sync_error.is_empty())
        .map(|registry| registry.name.clone())
        .collect();
    let mut apps: BTreeMap<String, App> = records
        .into_iter()
        .filter(|record| record.runtime != "builtin")
        .map(|record| (record.id.clone(), installed_app(record, &kept)))
        .collect();
    let mut highlighted = None;
    for registry in registries.iter().filter(|r| r.enabled && !r.needs_key()) {
        let index: RegistryIndex =
            serde_json::from_value(registry.cached_index_json.clone()).unwrap_or_default();
        highlighted = highlighted.or(index.highlighted);
        let stored =
            acloud_apps::artwork::list(&mut *cloud.connection().await?, &owner(&registry.id))
                .await?;
        for entry in index.packages.into_iter().filter(runs_here) {
            offer_entry(&mut apps, registry, entry, &stored);
        }
    }
    for page in pages {
        if let Some(app) = apps.get_mut(&page.plugin) {
            app.has_page = true;
        }
    }
    for app in apps.values_mut() {
        app.settings = entered.remove(&app.id).unwrap_or_default();
    }
    Ok(Catalog {
        apps: apps.into_values().collect(),
        highlighted,
        unreachable,
        language: instance.language,
    })
}

fn runs_here(entry: &RegistryPackageEntry) -> bool {
    require_component_runtime(Some(&entry.runtime)).is_ok()
        && permissions_of(&entry.scopes, &entry.http_hosts, &entry.ports)
            .iter()
            .all(|asked| is_known_capability(&asked.capability))
}

fn installed_app(record: InstalledPlugin, kept: &[PluginArtwork]) -> App {
    let manifest = manifest_of(&record);
    let listing = manifest
        .as_ref()
        .map(|found| found.listing.clone())
        .unwrap_or_default();
    let mut pictures = BTreeMap::new();
    for file in kept.iter().filter(|file| file.app == record.id) {
        pictures.insert(file.path.clone(), artwork_url(file));
    }
    let text = |pick: fn(&PluginManifest) -> &str| {
        manifest
            .as_ref()
            .map(|found| pick(found).to_owned())
            .unwrap_or_default()
    };
    App {
        id: record.id.clone(),
        name: Some(text(|m| &m.name))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| record.id.clone()),
        description: text(|m| &m.description),
        category: text(|m| &m.category),
        publisher: text(|m| &m.author),
        version: record.version.clone(),
        listing,
        pictures,
        installed: Some(record),
        offered: None,
        has_page: false,
        settings: BTreeMap::new(),
        needs_update: false,
    }
}

fn offer_entry(
    apps: &mut BTreeMap<String, App>,
    registry: &PluginRegistry,
    entry: RegistryPackageEntry,
    stored: &[PluginArtwork],
) {
    let app = apps.entry(entry.id.clone()).or_insert_with(|| App {
        id: entry.id.clone(),
        name: entry.name.clone(),
        description: entry.description.clone(),
        category: entry.category.clone(),
        publisher: entry.author.clone(),
        version: entry.version.clone(),
        listing: Listing::default(),
        pictures: BTreeMap::new(),
        installed: None,
        offered: None,
        has_page: false,
        settings: BTreeMap::new(),
        needs_update: false,
    });
    let source = app
        .installed
        .as_ref()
        .and_then(|record| record.source_registry_id.as_deref());
    let is_preferred = source == Some(registry.id.as_str());
    if app.offered.is_some() && !is_preferred {
        return;
    }
    app.name.clone_from(&entry.name);
    app.description.clone_from(&entry.description);
    app.category.clone_from(&entry.category);
    app.publisher.clone_from(&entry.author);
    app.version.clone_from(&entry.version);
    if entry.listing != Listing::default() {
        app.listing = entry.listing.clone();
    }
    for file in stored.iter().filter(|file| file.app == entry.id) {
        let is_listed = entry
            .artwork
            .iter()
            .any(|listed| listed.path == file.path && listed.sha256 == file.sha256);
        if is_listed {
            app.pictures.insert(file.path.clone(), artwork_url(file));
        }
    }
    app.offered = Some(Offered {
        registry: registry.clone(),
        entry,
    });
}

fn artwork_url(file: &PluginArtwork) -> String {
    format!("/store/artwork/{}", file.sha256)
}

pub(crate) fn name_of(record: &InstalledPlugin) -> String {
    manifest_of(record).map_or_else(|| record.id.clone(), |manifest| manifest.name)
}
