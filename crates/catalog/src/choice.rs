use std::collections::BTreeMap;

use acloud_api::StoreSourceView;
use acloud_apps::{InstalledPlugin, KeyChange, PluginArtwork, PluginRegistry};
use acloud_plugins::RegistryPackageEntry;
use acloud_plugins::listing::Listing;

use super::catalog::{App, Catalog, artwork_url};

const OWN_STORE: &str = "official";

#[derive(Clone)]
pub struct Offered {
    pub registry: PluginRegistry,
    pub entry: RegistryPackageEntry,
    pub key_changes: Vec<KeyChange>,
}

pub(crate) struct Listed {
    offered: Offered,
    pictures: BTreeMap<String, String>,
}

impl Listed {
    pub(crate) fn new(
        registry: &PluginRegistry,
        (entry, key_changes): (RegistryPackageEntry, Vec<KeyChange>),
        stored: &[PluginArtwork],
    ) -> Self {
        let is_listed = |file: &&PluginArtwork| {
            file.app == entry.id
                && entry
                    .artwork
                    .iter()
                    .any(|listed| listed.path == file.path && listed.sha256 == file.sha256)
        };
        let pictures = stored
            .iter()
            .filter(is_listed)
            .map(|file| (file.path.clone(), artwork_url(file)));
        Self {
            pictures: pictures.collect(),
            offered: Offered {
                registry: registry.clone(),
                entry,
                key_changes,
            },
        }
    }

    fn rank(&self) -> (bool, &str) {
        let id = self.offered.registry.id.as_str();
        (id != OWN_STORE, id)
    }

    pub(crate) fn is_from(&self, registry: &str) -> bool {
        self.offered.registry.id == registry
    }
}

pub(crate) fn of_the_app(
    installed: Option<&InstalledPlugin>,
    mut listed: Vec<Listed>,
) -> Vec<Listed> {
    if let Some(record) = installed {
        let source = record.source_registry_id.as_deref();
        listed.retain(|one| source.is_some_and(|source| one.is_from(source)));
    }
    listed.sort_by(|a, b| a.rank().cmp(&b.rank()));
    listed
}

impl App {
    pub(crate) fn of(first: &Listed) -> Self {
        let entry = &first.offered.entry;
        Self {
            id: entry.id.clone(),
            name: String::new(),
            description: String::new(),
            category: String::new(),
            publisher: String::new(),
            version: String::new(),
            listing: Listing::default(),
            pictures: BTreeMap::new(),
            installed: None,
            offered: None,
            sources: Vec::new(),
            has_page: false,
            settings: BTreeMap::new(),
            absence: None,
        }
    }

    pub(crate) fn listed_by(&mut self, sources: Vec<Listed>) {
        if let Some(first) = sources.first() {
            self.look_like(first);
        }
        self.offered = match sources.as_slice() {
            [only] => Some(only.offered.clone()),
            _ => None,
        };
        self.sources = sources;
    }

    fn look_like(
        &mut self,
        Listed {
            offered, pictures, ..
        }: &Listed,
    ) {
        let entry = &offered.entry;
        self.name.clone_from(&entry.name);
        self.description.clone_from(&entry.description);
        self.category.clone_from(&entry.category);
        if self.installed.is_none() {
            self.publisher.clone_from(&entry.author);
        }
        self.version.clone_from(&entry.version);
        if entry.listing != Listing::default() {
            self.listing = entry.listing.clone();
        }
        self.pictures.extend(pictures.clone());
    }

    pub(crate) fn must_choose_source(&self) -> bool {
        self.sources.len() > 1
    }

    pub fn source(&self) -> Option<String> {
        let offered = self.offered.as_ref()?;
        Some(offered.registry.name.clone())
    }

    pub(crate) fn sources(&self) -> Vec<StoreSourceView> {
        if !self.must_choose_source() {
            return Vec::new();
        }
        self.sources
            .iter()
            .map(|Listed { offered, .. }| StoreSourceView {
                registry_id: offered.registry.id.clone(),
                name: offered.registry.name.clone(),
                url: offered.registry.url.clone(),
                publisher: offered.entry.author.clone(),
                version: offered.entry.version.clone(),
            })
            .collect()
    }

    pub fn offer_of(self, registry: &str, sha256: &str) -> Option<Offered> {
        self.sources
            .into_iter()
            .map(|listed| listed.offered)
            .find(|offered| offered.registry.id == registry && offered.entry.sha256 == sha256)
    }
}

impl Catalog {
    pub fn choose(&mut self, id: &str, registry: &str) {
        let Some(app) = self.apps.iter_mut().find(|app| app.id == id) else {
            return;
        };
        let sources = std::mem::take(&mut app.sources);
        if let Some(chosen) = sources.iter().find(|listed| listed.is_from(registry)) {
            app.pictures.clear();
            app.listing = Listing::default();
            app.look_like(chosen);
            app.offered = Some(chosen.offered.clone());
        }
        app.sources = sources;
    }
}
