use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{
    StoreAppState, StoreAppView, StoreCardView, StoreOfferView, StorePageView, StorePermission,
    StorePermissionView, StorePictureView, StoreReleaseView, StoreSection,
};
use acloud_plugins::listing::{Highlightable, highlight, localized};
use acloud_plugins::offers::is_beyond;
use acloud_plugins::served::SERVE_CAPABILITY;
use acloud_plugins::{PluginManifest, PortEncryption, PortSection};
use acloud_rights::FREE_INTERFACES;
use acloud_rights::{capability_sentence, port_capability};
use acloud_runtime::Absence;
use semver::Version;

use super::catalog::{App, Catalog};
use super::outgoing::{self, outgoing_permissions};
use super::package::LICENCES;
use super::standing::Standing;
use super::turned_off;

pub struct Filter {
    pub section: StoreSection,
    pub category: Option<String>,
    pub query: String,
}

fn is_newer(offered: &str, installed: &str) -> bool {
    match (Version::parse(offered), Version::parse(installed)) {
        (Ok(offered), Ok(installed)) => offered > installed,
        (Ok(_), Err(_)) => true,
        _ => false,
    }
}

impl App {
    pub fn card(&self, language: &str) -> StoreCardView {
        let needs_cloud = self.needs_cloud();
        let state = match &self.installed {
            None => StoreAppState::Available,
            Some(record) if is_newer(&self.version, &record.version) && needs_cloud.is_none() => {
                StoreAppState::Update
            }
            Some(_) => StoreAppState::Installed,
        };
        let is_off = self
            .installed
            .as_ref()
            .is_some_and(|record| !record.enabled);
        StoreCardView {
            id: self.id.clone(),
            name: localized(&self.listing.names, language, &self.name).to_owned(),
            summary: localized(&self.listing.summaries, language, &self.description).to_owned(),
            category: self.category.clone(),
            version: self.version.clone(),
            icon_url: self
                .listing
                .icon
                .as_deref()
                .and_then(|path| self.pictures.get(path))
                .cloned(),
            screenshot: self.screenshots(language).into_iter().next(),
            state,
            is_off,
            open_url: self.has_page.then(|| format!("/apps/{}", self.id)),
            needs: self.missing_settings(language),
            needs_update: self.absence == Some(Absence::NeedsUpdate),
            cannot_start: self.absence == Some(Absence::Refused),
            needs_cloud,
        }
    }

    fn needs_cloud(&self) -> Option<String> {
        let entry = &self.offered.as_ref()?.entry;
        let is_running = self
            .installed
            .as_ref()
            .is_some_and(|record| record.version == entry.version);
        let needed = entry.min_acloud.as_deref()?;
        (!is_running && is_beyond(needed)).then(|| needed.to_owned())
    }

    pub(crate) fn permissions(&self) -> Vec<StorePermission> {
        let found = match (&self.offered, self.manifest()) {
            (Some(offered), _) => {
                let entry = &offered.entry;
                let mut all = permissions_of(&entry.scopes, &entry.http_hosts, &entry.ports);
                all.extend(outgoing_permissions(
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

    fn screenshots(&self, language: &str) -> Vec<StorePictureView> {
        self.listing
            .screenshots
            .iter()
            .filter_map(|shot| {
                Some(StorePictureView {
                    url: self.pictures.get(shot.file())?.clone(),
                    alt: shot
                        .alt()
                        .map_or("", |alt| localized(alt, language, ""))
                        .to_owned(),
                })
            })
            .collect()
    }

    fn releases(&self, language: &str) -> Vec<StoreReleaseView> {
        self.listing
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

    fn languages(&self) -> Vec<String> {
        let listed: BTreeSet<&String> = self
            .listing
            .names
            .keys()
            .chain(self.listing.summaries.keys())
            .collect();
        listed.into_iter().cloned().collect()
    }
}

impl Catalog {
    pub fn page(&self, filter: Filter, today: &str) -> StorePageView {
        let language = &self.language;
        let cards: Vec<StoreCardView> = self.apps.iter().map(|app| app.card(language)).collect();
        let Side {
            categories,
            updates,
        } = side(&cards);
        let needle = filter.query.trim().to_lowercase();
        let is_front = filter.section == StoreSection::Discover
            && filter.category.is_none()
            && needle.is_empty();
        let highlighted = is_front.then(|| self.leading(today)).flatten();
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
            unreachable: self.unreachable.clone(),
            removed: Vec::new(),
        }
    }

    pub fn view(&self, app: &App, offer: Option<StoreOfferView>) -> StoreAppView {
        let language = &self.language;
        let cards: Vec<_> = self.apps.iter().map(|app| app.card(language)).collect();
        let side = side(&cards);
        let picture = |path: &str| app.pictures.get(path).cloned();
        StoreAppView {
            description: localized(&app.listing.descriptions, language, &app.description)
                .to_owned(),
            publisher: app.publisher.clone(),
            screenshots: app.screenshots(language),
            video_url: app.listing.video.as_deref().and_then(picture),
            releases: app.releases(language),
            permissions: described(app.permissions(), language),
            languages: app.languages(),
            licences_url: picture(LICENCES),
            categories: side.categories,
            updates: side.updates,
            offer,
            card: app.card(language),
        }
    }

    fn leading(&self, today: &str) -> Option<&str> {
        let apps: Vec<Highlightable<'_>> = self
            .apps
            .iter()
            .map(|app| Highlightable {
                id: &app.id,
                is_installed: app.installed.is_some(),
                changelog: &app.listing.changelog,
            })
            .collect();
        highlight(self.highlighted.as_deref(), &apps, today)
    }
}

pub fn installed_permissions(
    standing: &Standing,
    app: &App,
    language: &str,
) -> Vec<StorePermissionView> {
    let manifest = app.manifest();
    let asked = manifest.as_ref().map_or_else(
        || app.permissions(),
        |found| declared(found).into_iter().collect(),
    );
    let mut permissions = described(asked, language);
    turned_off::mark(&standing.refused, &app.id, &mut permissions);
    if let Some(manifest) = manifest {
        explain(&mut permissions, &manifest, language);
    }
    permissions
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
    let read = manifest.reads_all.iter().flat_map(|section| {
        section.kinds.iter().map(|kind| StorePermission {
            capability: READ_ALL_CAPABILITY.to_owned(),
            resource: Some(kind.clone()),
        })
    });
    all.extend(signing);
    all.extend(served);
    all.extend(read);
    all.extend(outgoing_permissions(
        &manifest.connects,
        manifest.lookups.as_ref(),
    ));
    all
}

const READ_ALL_CAPABILITY: &str = "read-all";

pub const fn signing_capability(is_own: bool) -> &'static str {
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
    if permission.capability == READ_ALL_CAPABILITY {
        let kind = permission.resource.as_ref()?;
        let section = manifest
            .reads_all
            .iter()
            .find(|section| section.kinds.contains(kind));
        return section.map(|section| &section.why);
    }
    if [signing_capability(false), signing_capability(true)]
        .contains(&permission.capability.as_str())
    {
        let name = permission.resource.as_deref().unwrap_or_default();
        return manifest.signing.get(name).map(|section| &section.why);
    }
    outgoing::reason(&manifest.connects, manifest.lookups.as_ref(), permission)
}

pub(crate) fn permissions_of(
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

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn only_a_higher_version_is_an_update() {
        assert!(is_newer("1.10.0", "1.9.0"));
        assert!(!is_newer("1.0.0", "1.0.1"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("latest", "1.0.0"));
    }

    #[test]
    fn whatever_differs_from_an_unreadable_version_is_offered() {
        assert!(is_newer("1.0.0", "2026-12"));
        assert!(!is_newer("2026-12", "2026-12"));
    }
}
