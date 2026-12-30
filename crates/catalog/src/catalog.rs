use std::collections::{BTreeMap, HashMap};

use acloud_apps::{
    DEFAULT_COMPONENT_SCOPE, INSTALLED_ARTWORK, InstalledPlugin, PluginArtwork, PluginRegistry,
    artwork, pages, settings,
};
use acloud_plugins::listing::Listing;
use acloud_plugins::manifest::require_component_runtime;
use acloud_plugins::{PluginManifest, RegistryIndex, RegistryPackageEntry};
use acloud_rights::is_known_capability;
use acloud_runtime::Absence;
use serde_json::Value;
use sqlx::PgConnection;

use super::permissions::permissions_of;
use super::sync::owner;

pub struct Offered {
    pub registry: PluginRegistry,
    pub entry: RegistryPackageEntry,
}

pub struct App {
    pub id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) category: String,
    pub(crate) publisher: String,
    pub(crate) version: String,
    pub(crate) listing: Listing,
    pub(crate) pictures: BTreeMap<String, String>,
    pub installed: Option<InstalledPlugin>,
    pub offered: Option<Offered>,
    pub(crate) has_page: bool,
    pub(crate) settings: BTreeMap<String, Value>,
    pub absence: Option<Absence>,
}

impl App {
    pub(crate) fn manifest(&self) -> Option<PluginManifest> {
        self.installed.as_ref().and_then(manifest_of)
    }
}

pub struct Catalog {
    pub apps: Vec<App>,
    pub(crate) highlighted: Option<String>,
    pub(crate) unreachable: Vec<String>,
    pub language: String,
}

pub fn manifest_of(record: &InstalledPlugin) -> Option<PluginManifest> {
    serde_json::from_value(record.manifest_json.clone()).ok()
}

pub struct Seen {
    pub language: String,
    pub absences: HashMap<String, Absence>,
}

impl Catalog {
    pub async fn load(c: &mut PgConnection, seen: Seen) -> acloud_base::Result<Self> {
        let records = acloud_apps::installed(c).await?;
        let mut registries = acloud_apps::registries::list(c).await?;
        let mut pictures = artwork::by_owner(c).await?;
        let pages = pages::list(c, DEFAULT_COMPONENT_SCOPE).await?;
        let mut entered = settings::entered(c, DEFAULT_COMPONENT_SCOPE).await?;
        let kept = pictures.remove(INSTALLED_ARTWORK).unwrap_or_default();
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
            let stored = pictures.remove(&owner(&registry.id)).unwrap_or_default();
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
            app.absence = seen.absences.get(&app.id).copied();
        }
        Ok(Self {
            apps: apps.into_values().collect(),
            highlighted,
            unreachable,
            language: seen.language,
        })
    }

    pub fn app(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|app| app.id == id)
    }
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
        absence: None,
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
        absence: None,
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
