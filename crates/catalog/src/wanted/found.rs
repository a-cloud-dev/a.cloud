use std::collections::BTreeMap;

use acloud_api::{WantedApp, WantedSource, WantedState};
use acloud_apps::index_age::refuse_outdated;
use acloud_apps::registries::without_secrets;
use acloud_apps::withdrawals::in_effect;
use acloud_apps::{
    ComponentError, ComponentImport, InstalledComponent, PluginRegistry, registries,
};
use acloud_people::By;
use acloud_people::managers::Ability;
use acloud_plugins::offers::is_beyond;
use acloud_plugins::{FetchIndexResult, PluginManifest, RegistryIndex, require_public_key};
use serde_json::json;

use super::PlanError;
use crate::At;
use crate::choice::Offered;
use crate::package::{Package, fetch};
use crate::standing::Standing;
use crate::token::client_for;

pub(super) struct Candidate {
    pub(super) id: String,
    pub(super) manifest: PluginManifest,
    pub(super) digest: String,
    pub(super) imports: Vec<ComponentImport>,
    pub(super) exports: Vec<String>,
    pub(super) code: Found,
}

pub(super) enum Found {
    Stored(Box<InstalledComponent>),
    New(Box<Offered>, Box<Package>),
}

fn wrong(sentence: String) -> PlanError {
    PlanError::Wrong(vec![sentence])
}

fn withdrawn_by<'a>(all: &'a [(String, String)], version: &str) -> Option<&'a String> {
    all.iter()
        .find(|(one, _)| version.is_empty() || one == version)
        .map(|(_, source)| source)
}

fn new_source(id: &str, wanted: &WantedSource) -> PluginRegistry {
    PluginRegistry {
        id: id.to_owned(),
        name: wanted.name.trim().to_owned(),
        url: wanted.url.trim().to_owned(),
        public_key_ed25519: wanted.public_key.trim().to_owned(),
        enabled: true,
        etag: String::new(),
        cached_index_json: json!({}),
        synced_at: None,
        sync_error: String::new(),
    }
}

pub(super) struct Sources {
    pub(super) all: BTreeMap<String, PluginRegistry>,
    pub(super) changed: Vec<PluginRegistry>,
    pub(super) held: Vec<String>,
    pub(super) notes: Vec<String>,
}

pub(super) fn sources(
    known: Vec<PluginRegistry>,
    wanted: &BTreeMap<String, WantedSource>,
) -> Result<Sources, Vec<String>> {
    let known = known
        .into_iter()
        .filter(|one| one.enabled && !one.needs_key());
    let mut all: BTreeMap<String, PluginRegistry> =
        known.map(|one| (one.id.clone(), one)).collect();
    let (mut changed, mut held, mut problems) = (Vec::new(), Vec::new(), Vec::new());
    let mut notes = Vec::new();
    for (id, one) in wanted {
        let key = one.public_key.trim();
        if require_public_key(key).is_err() {
            problems.push(format!(
                "The public key of the source {id} is not readable."
            ));
            continue;
        }
        match all.get(id) {
            Some(before) if !before.public_key_ed25519.eq_ignore_ascii_case(key) => {
                problems.push(format!(
                    "The source {id} already exists with another key. Give yours another name."
                ));
            }
            Some(before) if before.url == one.url.trim() => held.push(id.clone()),
            Some(before) if without_secrets(&before.url) == one.url.trim() => {
                held.push(id.clone());
                notes.push(format!(
                    "The address of the source {id} holds an access that is not in the file. It stays."
                ));
            }
            Some(before) => changed.push(PluginRegistry {
                url: one.url.trim().to_owned(),
                ..before.clone()
            }),
            None => changed.push(new_source(id, one)),
        }
    }
    all.extend(changed.iter().map(|one| (one.id.clone(), one.clone())));
    if problems.is_empty() {
        Ok(Sources {
            all,
            changed,
            held,
            notes,
        })
    } else {
        Err(problems)
    }
}

pub(super) struct Shelves<'a> {
    at: &'a At<'a>,
    sources: &'a BTreeMap<String, PluginRegistry>,
    read: BTreeMap<String, RegistryIndex>,
}

impl<'a> Shelves<'a> {
    pub(super) const fn new(at: &'a At<'a>, sources: &'a BTreeMap<String, PluginRegistry>) -> Self {
        Self {
            at,
            sources,
            read: BTreeMap::new(),
        }
    }

    async fn index(&mut self, source: &PluginRegistry) -> Result<&RegistryIndex, PlanError> {
        if !self.read.contains_key(&source.id) {
            let unread = |error: &dyn std::fmt::Display| {
                wrong(format!("The source {} cannot be read: {error}.", source.id))
            };
            let client = client_for(self.at, (&source.id, &source.url))
                .await
                .map_err(|error| unread(&error))?;
            let answer = client
                .fetch_index_if_changed(&source.url, &source.public_key_ed25519, None)
                .await
                .map_err(|error| unread(&error))?;
            let index = match answer {
                FetchIndexResult::Updated { index, .. } => index,
                FetchIndexResult::NotModified => RegistryIndex::default(),
            };
            let mut connection = self.at.db.connection().await?;
            match refuse_outdated(&mut connection, &source.id, index.generated_at).await {
                Err(ComponentError::Core(error)) => return Err(error.into()),
                judged => judged.map_err(|error| unread(&error))?,
            }
            let (sound, _) = index.with_sound_names();
            self.read.insert(source.id.clone(), sound);
        }
        Ok(&self.read[&source.id])
    }

    async fn offered(
        &mut self,
        (id, version): (&str, Option<&str>),
        named: Option<&str>,
    ) -> Result<Offered, PlanError> {
        let sources = self.sources;
        if let Some(missing) = named.filter(|name| !sources.contains_key(*name)) {
            return Err(wrong(format!("There is no source {missing} for {id}.")));
        }
        let asked = sources
            .values()
            .filter(|one| named.is_none_or(|name| name == one.id));
        let (mut found, mut versions, mut withdrawn) = (Vec::new(), Vec::new(), Vec::new());
        for source in asked {
            let index = self.index(source).await?;
            for entry in index.packages.iter().rev().filter(|entry| entry.id == id) {
                if index
                    .withdrawn
                    .iter()
                    .any(|one| one.covers(id, &entry.version))
                {
                    withdrawn.push((entry.version.clone(), source.id.clone()));
                    continue;
                }
                versions.push(entry.version.clone());
                if version.is_none_or(|version| entry.version == version) {
                    found.push(Offered {
                        registry: source.clone(),
                        entry: entry.clone(),
                    });
                }
            }
        }
        if version.is_none() {
            found.sort_by_key(|one| semver::Version::parse(&one.entry.version).ok());
            found.drain(..found.len().saturating_sub(1));
        }
        let version = version.unwrap_or_default();
        match (found.pop(), found.is_empty()) {
            (Some(only), true) => Ok(only),
            (Some(_), false) => Err(wrong(format!(
                "Several sources have {id} {version}. Name one with source."
            ))),
            (None, _) if let Some(source) = withdrawn_by(&withdrawn, version) => Err(wrong(
                format!("The source {source} withdrew {id} {version}. Take another version."),
            )),
            (None, _) if versions.is_empty() => Err(wrong(format!("No source has an app {id}."))),
            (None, _) => Err(wrong(format!(
                "{id} {version} is in no source. There is: {}.",
                versions.join(", ")
            ))),
        }
    }

    async fn require_startable(&self, id: &str) -> Result<(), PlanError> {
        let mut connection = self.at.db.connection().await?;
        match in_effect(&mut connection, id).await? {
            Some(found) if found.stops && !found.is_overruled => Err(wrong(format!(
                "The source of {id} withdrew version {}. Take another version.",
                found.version
            ))),
            _ => Ok(()),
        }
    }

    pub(super) async fn candidate(
        &mut self,
        standing: &Standing,
        (id, wanted): (&str, &WantedApp),
    ) -> Result<Candidate, PlanError> {
        let record = standing.app(id);
        let own = record.and_then(|found| found.source_registry_id.as_deref());
        let source = wanted.source.as_deref().or(own);
        if let Some(own) = own.filter(|own| source != Some(own)) {
            return Err(wrong(format!(
                "{id} came from the source {own} and only gets versions from there. \
                 Name {own} as its source or leave source out."
            )));
        }
        let active = standing.active().find(|row| row.plugin == id);
        if let Some(row) = active.filter(|row| row.version == wanted.version) {
            let is_off = record.is_none_or(|record| !record.enabled);
            if wanted.enabled && is_off {
                self.require_startable(id).await?;
            }
            return stored(row);
        }
        let offered = self.offered((id, Some(&wanted.version)), source).await?;
        let package = fetch(self.at, &offered).await?;
        unpacked(offered, package)
    }
}

pub async fn manifest_of(
    at: &At<'_>,
    by: &By<'_>,
    (id, version): (&str, Option<&str>),
) -> Result<PluginManifest, PlanError> {
    let mut tx = at.db.begin();
    let c = tx.conn().await?;
    let reach = by.managing(c, Ability::ReadApps).await?.reach;
    if reach.is_some_and(|reach| !reach.reaches(id)) {
        return Err(acloud_base::Error::Forbidden.into());
    }
    let known = registries::list(c).await?;
    let standing = Standing::read(&mut tx).await?;
    drop(tx);
    let active = standing.active().find(|row| row.plugin == id);
    if let Some(row) = active.filter(|row| version.is_none_or(|version| row.version == version)) {
        return Ok(stored(row)?.manifest);
    }
    let found = sources(known, &BTreeMap::new()).map_err(PlanError::Wrong)?;
    let mut shelves = Shelves::new(at, &found.all);
    let source = standing
        .app(id)
        .and_then(|found| found.source_registry_id.as_deref());
    let offered = shelves.offered((id, version), source).await?;
    Ok(fetch(at, &offered).await?.manifest)
}

fn stored(row: &InstalledComponent) -> Result<Candidate, PlanError> {
    let manifest = serde_json::from_value(row.manifest.clone());
    let unreadable = |_| wrong(format!("The stored package of {} is damaged.", row.plugin));
    Ok(Candidate {
        id: row.plugin.clone(),
        manifest: manifest.map_err(unreadable)?,
        digest: row.digest.clone(),
        imports: row.imports.clone(),
        exports: row.exports.clone(),
        code: Found::Stored(Box::new(row.clone())),
    })
}

fn unpacked(offered: Offered, package: Package) -> Result<Candidate, PlanError> {
    let manifest = package.manifest.clone();
    let named = format!("{} {}", manifest.name, manifest.version);
    if is_beyond(&manifest.min_acloud) {
        return Err(wrong(format!(
            "{named} needs a.cloud {}. Update a.cloud first.",
            manifest.min_acloud
        )));
    }
    let (imports, exports) = match &package.component.interfaces {
        Ok((imports, exports)) => (imports.clone(), exports.clone()),
        Err(reason) => return Err(wrong(format!("{named} cannot run here: {reason}"))),
    };
    Ok(Candidate {
        id: manifest.id.clone(),
        digest: package.component.digest.clone(),
        manifest,
        imports,
        exports,
        code: Found::New(Box::new(offered), Box::new(package)),
    })
}

pub(super) fn not_yet(wanted: &WantedState) -> Vec<String> {
    let mut problems = Vec::new();
    if !wanted.pools.is_empty() {
        problems.push("Pools are not available yet. Take [pools] out of the file.".to_owned());
    }
    for (id, app) in &wanted.apps {
        if app.pool.is_some() {
            problems.push(format!(
                "Pools are not available yet. Take pool out of {id}."
            ));
        }
        if app.most.is_some() {
            problems.push(format!(
                "The share of a server is not available yet. Take most out of {id}."
            ));
        }
    }
    problems
}
