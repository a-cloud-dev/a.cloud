use std::collections::BTreeMap;

use acloud_core::Cloud;
use acloud_core::plugins::{INSTALLED_ARTWORK, InstalledPlugin, PluginArtwork, PluginRegistry};
use acloud_plugins::listing::{Listing, Screenshot, Texts};
use acloud_plugins::{PluginManifest, RegistryIndex, RegistryPackageEntry};
use axum::http::HeaderMap;

use super::language;
use super::sync::owner;
use crate::http::handlers::admin_store_views::{SuiteApp, suite_apps, suite_listing};

pub(crate) struct Offered {
    pub(crate) registry: PluginRegistry,
    pub(crate) entry: RegistryPackageEntry,
}

pub(crate) struct Builtin {
    pub(crate) home: Option<String>,
    pub(crate) is_off: bool,
}

pub(crate) struct App {
    pub(crate) builtin: Option<Builtin>,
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
    headers: &HeaderMap,
) -> Result<Catalog, acloud_core::Error> {
    let mut found = load(cloud).await?;
    found.language = language::preferred(headers, &found.language);
    Ok(found)
}

pub(crate) async fn load(cloud: &Cloud) -> Result<Catalog, acloud_core::Error> {
    let (records, mut registries, settings, kept) = tokio::try_join!(
        cloud.plugins.list_plugins(),
        cloud.plugins.list_registries(),
        cloud.instance.read(),
        cloud.plugins.list_artwork(INSTALLED_ARTWORK),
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
        let stored = cloud.plugins.list_artwork(&owner(&registry.id)).await?;
        for entry in index.packages {
            offer_entry(&mut apps, registry, entry, &stored);
        }
    }
    for suite in suite_apps() {
        adopt(&mut apps, &suite, &settings.disabled_apps)?;
    }
    Ok(Catalog {
        apps: apps.into_values().collect(),
        highlighted,
        unreachable,
        language: settings.language,
    })
}

fn installed_app(record: InstalledPlugin, kept: &[PluginArtwork]) -> App {
    let manifest = manifest_of(&record);
    let listing = manifest
        .as_ref()
        .map(|found| found.listing.clone())
        .unwrap_or_default();
    let mut pictures = BTreeMap::new();
    if record.runtime != "component" {
        for (_, path) in acloud_plugins::artwork::declared(&listing) {
            let url = format!("/plugin-assets/{}/{}/{path}", record.id, record.version);
            pictures.insert(path.to_owned(), url);
        }
    }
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
        builtin: None,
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
    }
}

fn offer_entry(
    apps: &mut BTreeMap<String, App>,
    registry: &PluginRegistry,
    entry: RegistryPackageEntry,
    stored: &[PluginArtwork],
) {
    let app = apps.entry(entry.id.clone()).or_insert_with(|| App {
        builtin: None,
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

fn adopt(
    apps: &mut BTreeMap<String, App>,
    suite: &SuiteApp,
    disabled: &[String],
) -> Result<(), acloud_core::Error> {
    let app = apps.entry(suite.id.to_owned()).or_insert_with(|| App {
        builtin: None,
        id: suite.id.to_owned(),
        name: suite.name.to_owned(),
        description: suite.description.to_owned(),
        category: suite.category.to_owned(),
        publisher: String::new(),
        version: suite.version.to_owned(),
        listing: Listing::default(),
        pictures: BTreeMap::new(),
        installed: None,
        offered: None,
    });
    if app.installed.is_some() {
        return Ok(());
    }
    if let Some(source) = suite_listing(suite.id) {
        let own = Listing::parse(source)
            .map_err(|error| acloud_core::Error::invalid("listing", error.to_string()))?;
        fill(&mut app.listing.names, own.names);
        fill(&mut app.listing.summaries, own.summaries);
        fill(&mut app.listing.descriptions, own.descriptions);
    }
    if app.listing.icon.is_none() {
        app.listing.icon = Some(suite.icon.to_owned());
        app.pictures
            .insert(suite.icon.to_owned(), suite.icon.to_owned());
    }
    if app.listing.screenshots.is_empty() {
        for &shot in suite.screenshots {
            app.listing
                .screenshots
                .push(Screenshot::Path(shot.to_owned()));
            app.pictures.insert(shot.to_owned(), shot.to_owned());
        }
    }
    suite.version.clone_into(&mut app.version);
    app.offered = None;
    app.builtin = Some(Builtin {
        home: suite.home.map(str::to_owned),
        is_off: disabled.iter().any(|off| off == suite.id),
    });
    Ok(())
}

fn fill(texts: &mut Texts, own: Texts) {
    for (language, text) in own {
        texts.entry(language).or_insert(text);
    }
}

fn artwork_url(file: &PluginArtwork) -> String {
    format!("/store/artwork/{}", file.sha256)
}
