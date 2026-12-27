use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{
    StoreAppState, StoreCardView, StorePageView, StorePermission, StorePermissionView,
    StorePictureView, StoreReleaseView, StoreSection,
};
use acloud_plugins::listing::{Highlightable, highlight, localized};
use acloud_plugins::served::SERVE_CAPABILITY;
use acloud_plugins::{PluginManifest, PortEncryption, PortSection};
use acloud_rights::require::FREE_INTERFACES;
use acloud_rights::{capability_sentence, port_capability};

use super::catalog::{App, Catalog};
use super::outgoing;
use super::settings;
use crate::services::component_runtime::Absence;

pub(crate) struct Filter {
    pub(crate) section: StoreSection,
    pub(crate) category: Option<String>,
    pub(crate) query: String,
}

pub(crate) fn card(app: &App, language: &str) -> StoreCardView {
    let state = match &app.installed {
        None => StoreAppState::Available,
        Some(record) if record.version != app.version => StoreAppState::Update,
        Some(_) => StoreAppState::Installed,
    };
    let is_off = app.installed.as_ref().is_some_and(|record| !record.enabled);
    StoreCardView {
        id: app.id.clone(),
        name: localized(&app.listing.names, language, &app.name).to_owned(),
        summary: localized(&app.listing.summaries, language, &app.description).to_owned(),
        category: app.category.clone(),
        version: app.version.clone(),
        icon_url: app
            .listing
            .icon
            .as_deref()
            .and_then(|path| app.pictures.get(path))
            .cloned(),
        screenshot: screenshots(app, language).into_iter().next(),
        state,
        is_off,
        open_url: app.has_page.then(|| format!("/apps/{}", app.id)),
        needs: settings::missing(app, language),
        needs_update: app.absence == Some(Absence::NeedsUpdate),
        cannot_start: app.absence == Some(Absence::Refused),
    }
}

pub(crate) fn screenshots(app: &App, language: &str) -> Vec<StorePictureView> {
    app.listing
        .screenshots
        .iter()
        .filter_map(|shot| {
            Some(StorePictureView {
                url: app.pictures.get(shot.file())?.clone(),
                alt: shot
                    .alt()
                    .map_or("", |alt| localized(alt, language, ""))
                    .to_owned(),
            })
        })
        .collect()
}

pub(crate) fn releases(app: &App, language: &str) -> Vec<StoreReleaseView> {
    app.listing
        .changelog
        .iter()
        .map(|release| StoreReleaseView {
            version: release.version.clone(),
            date: release.date.clone(),
            entries: release
                .entries
                .get(language)
                .or_else(|| release.entries.get("en"))
                .cloned()
                .unwrap_or_default(),
        })
        .collect()
}

pub(crate) fn declared(manifest: &PluginManifest) -> BTreeSet<StorePermission> {
    let signing = manifest.signing.iter().map(|(name, key)| StorePermission {
        capability: signing_capability(key.kind.is_some()).to_owned(),
        resource: Some(name.clone()),
    });
    let served = manifest.serves.iter().map(|serve| StorePermission {
        capability: SERVE_CAPABILITY.to_owned(),
        resource: Some(serve.path.clone()),
    });
    let mut all = permissions_of(
        &manifest.capabilities.scopes,
        &manifest.capabilities.http,
        &manifest.ports,
    );
    all.extend(signing);
    all.extend(served);
    all.extend(outgoing::permissions(
        &manifest.connects,
        manifest.lookups.as_ref(),
    ));
    all
}

pub(crate) const fn signing_capability(is_own: bool) -> &'static str {
    if is_own { "own-signing" } else { "signing" }
}

pub(crate) fn explain(
    views: &mut [StorePermissionView],
    manifest: &PluginManifest,
    language: &str,
) {
    for view in views {
        let why = reason(manifest, &view.permission);
        if let Some(why) = why.and_then(|said| said.get(language).or_else(|| said.get("en"))) {
            let says = if language == "de" {
                "Die App schreibt"
            } else {
                "The app says"
            };
            view.hint = format!("{}. {says}: {why}", view.hint);
        }
    }
}

fn reason<'a>(
    manifest: &'a PluginManifest,
    permission: &StorePermission,
) -> Option<&'a BTreeMap<String, String>> {
    if [signing_capability(false), signing_capability(true)]
        .contains(&permission.capability.as_str())
    {
        let name = permission.resource.as_deref().unwrap_or_default();
        return manifest.signing.get(name).map(|section| &section.why);
    }
    outgoing::reason(&manifest.connects, manifest.lookups.as_ref(), permission)
}

pub(super) fn permissions_of(
    scopes: &[String],
    hosts: &[String],
    ports: &[PortSection],
) -> BTreeSet<StorePermission> {
    let asked = scopes
        .iter()
        .filter(|scope| !FREE_INTERFACES.contains(&scope.as_str()));
    let scopes = asked.map(|scope| StorePermission {
        capability: scope.clone(),
        resource: None,
    });
    let hosts = hosts.iter().map(|host| StorePermission {
        capability: "http".to_owned(),
        resource: Some(host.clone()),
    });
    let ports = ports.iter().map(|port| StorePermission {
        capability: port_capability(port.encryption == PortEncryption::Always).to_owned(),
        resource: Some(port.port.to_string()),
    });
    scopes.chain(hosts).chain(ports).collect()
}

pub(crate) fn described(
    permissions: impl IntoIterator<Item = StorePermission>,
    language: &str,
) -> Vec<StorePermissionView> {
    permissions
        .into_iter()
        .map(|permission| {
            let said = capability_sentence(
                &permission.capability,
                permission.resource.as_deref(),
                language,
            );
            StorePermissionView {
                permission,
                title: said.title,
                hint: said.hint,
                is_new: false,
                is_turned_off: false,
            }
        })
        .collect()
}

pub(crate) fn app_permissions(app: &App) -> Vec<StorePermission> {
    let found = match (&app.offered, app.manifest()) {
        (Some(offered), _) => {
            let entry = &offered.entry;
            let mut all = permissions_of(&entry.scopes, &entry.http_hosts, &entry.ports);
            all.extend(outgoing::permissions(
                &entry.connects,
                entry.lookups.as_ref(),
            ));
            all
        }
        (None, Some(manifest)) => declared(&manifest),
        (None, None) => BTreeSet::new(),
    };
    found.into_iter().collect()
}

pub(crate) struct Side {
    pub(crate) categories: Vec<String>,
    pub(crate) updates: u32,
}

pub(crate) fn side(cards: &[StoreCardView]) -> Side {
    let updates = cards
        .iter()
        .filter(|card| card.state == StoreAppState::Update)
        .count();
    let categories: BTreeSet<String> = cards
        .iter()
        .map(|card| card.category.clone())
        .filter(|category| !category.is_empty())
        .collect();
    Side {
        categories: categories.into_iter().collect(),
        updates: u32::try_from(updates).unwrap_or(u32::MAX),
    }
}

pub(crate) fn languages(app: &App) -> Vec<String> {
    let listed: BTreeSet<&String> = app
        .listing
        .names
        .keys()
        .chain(app.listing.summaries.keys())
        .collect();
    listed.into_iter().cloned().collect()
}

pub(crate) fn page(catalog: &Catalog, filter: Filter, today: &str) -> StorePageView {
    let language = &catalog.language;
    let cards: Vec<StoreCardView> = catalog.apps.iter().map(|app| card(app, language)).collect();
    let Side {
        categories,
        updates,
    } = side(&cards);
    let needle = filter.query.trim().to_lowercase();
    let is_front =
        filter.section == StoreSection::Discover && filter.category.is_none() && needle.is_empty();
    let highlighted = is_front.then(|| leading(catalog, today)).flatten();
    let apps = cards
        .iter()
        .filter(|card| match filter.section {
            StoreSection::Discover => true,
            StoreSection::Installed => card.state != StoreAppState::Available,
            StoreSection::Updates => card.state == StoreAppState::Update,
        })
        .filter(|card| {
            filter
                .category
                .as_ref()
                .is_none_or(|category| category == &card.category)
        })
        .filter(|card| {
            format!("{} {}", card.name, card.summary)
                .to_lowercase()
                .contains(&needle)
        })
        .cloned()
        .collect();
    StorePageView {
        section: filter.section,
        category: filter.category,
        query: filter.query,
        categories,
        highlight: cards
            .iter()
            .find(|card| Some(card.id.as_str()) == highlighted)
            .cloned(),
        apps,
        updates,
        unreachable: catalog.unreachable.clone(),
        removed: Vec::new(),
    }
}

fn leading<'a>(catalog: &'a Catalog, today: &str) -> Option<&'a str> {
    let apps: Vec<Highlightable<'a>> = catalog
        .apps
        .iter()
        .map(|app| Highlightable {
            id: &app.id,
            is_installed: app.installed.is_some(),
            changelog: &app.listing.changelog,
        })
        .collect();
    highlight(catalog.highlighted.as_deref(), &apps, today)
}
