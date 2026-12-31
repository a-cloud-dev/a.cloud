use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{WantedApp, WantedSource, WantedState};
use acloud_apps::registries::without_secrets;
use acloud_apps::{ComponentImport, InstalledComponent, PluginRegistry, registries};
use acloud_people::By;
use acloud_people::managers::Ability;
use acloud_plugins::offers::is_beyond;
use acloud_plugins::{
    FetchIndexResult, PluginError, PluginManifest, RegistryIndex, require_public_key,
};
use serde_json::json;

use super::PlanError;
use crate::At;
use crate::admission::PackageError;
use crate::catalog::Offered;
use crate::package::{Package, fetch};
use crate::standing::Standing;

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

pub(super) fn is_trusted(trusted: &[String], key: &str) -> bool {
    trusted.contains(&key.trim().to_ascii_lowercase())
}

pub(super) fn require_held(
    known: &[PluginRegistry],
    trusted: &[String],
    wanted: &WantedState,
) -> Result<(), PlanError> {
    let is_held = |id: &String, one: &WantedSource| {
        let mut usable = known
            .iter()
            .filter(|known| known.enabled && !known.needs_key());
        usable.any(|known| {
            let key = one.public_key.trim();
            known.id == *id
                && known.public_key_ed25519.trim().eq_ignore_ascii_case(key)
                && without_secrets(&known.url) == one.url.trim()
                && is_trusted(trusted, key)
        })
    };
    let described = &wanted.sources;
    let other = described.iter().filter(|(id, one)| !is_held(id, one));
    let used = wanted.apps.values().filter_map(|app| app.source.as_ref());
    let unknown = used.filter(|id| !described.contains_key(*id));
    let other: BTreeSet<&str> = other
        .map(|(id, _)| id)
        .chain(unknown)
        .map(String::as_str)
        .collect();
    if other.is_empty() {
        return Ok(());
    }
    let other: Vec<&str> = other.into_iter().collect();
    Err(super::not_allowed(&format!(
        "This key may not add, move or trust sources of apps (it lacks sources:write), and these \
         are not set up exactly as the file says: {}.",
        other.join(", ")
    )))
}

pub(super) struct Sources {
    pub(super) all: BTreeMap<String, PluginRegistry>,
    pub(super) changed: Vec<PluginRegistry>,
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
    let (mut changed, mut notes, mut problems) = (Vec::new(), Vec::new(), Vec::new());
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
            Some(before) if before.url == one.url.trim() => {}
            Some(before) if without_secrets(&before.url) == one.url.trim() => {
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
            notes,
        })
    } else {
        Err(problems)
    }
}

pub(super) struct Shelves<'a> {
    at: &'a At<'a>,
    sources: &'a BTreeMap<String, PluginRegistry>,
    tells_why: bool,
    read: BTreeMap<String, RegistryIndex>,
}

impl<'a> Shelves<'a> {
    pub(super) const fn new(
        at: &'a At<'a>,
        sources: &'a BTreeMap<String, PluginRegistry>,
        tells_why: bool,
    ) -> Self {
        Self {
            at,
            sources,
            tells_why,
            read: BTreeMap::new(),
        }
    }

    fn unread(&self, what: &str, why: &PluginError) -> PlanError {
        wrong(if self.tells_why {
            format!("{what} cannot be read: {why}")
        } else {
            format!("{what} cannot be read.")
        })
    }

    async fn package(&self, offered: &Offered) -> Result<Package, PlanError> {
        fetch(self.at, offered).await.map_err(|error| match error {
            PackageError::Package(why) => {
                let (app, source) = (&offered.entry.id, &offered.registry.id);
                self.unread(
                    &format!("The package of {app} from the source {source}"),
                    &why,
                )
            }
            other => other.into(),
        })
    }

    async fn index(&mut self, source: &PluginRegistry) -> Result<&RegistryIndex, PlanError> {
        if !self.read.contains_key(&source.id) {
            let client = self.at.client;
            let answer = client
                .fetch_index_if_changed(&source.url, &source.public_key_ed25519, None)
                .await
                .map_err(|why| self.unread(&format!("The source {}", source.id), &why))?;
            let index = match answer {
                FetchIndexResult::Updated { index, .. } => index,
                FetchIndexResult::NotModified => RegistryIndex::default(),
            };
            self.read.insert(source.id.clone(), index);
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
        let (mut found, mut versions) = (Vec::new(), Vec::new());
        for source in asked {
            let index = match self.index(source).await {
                Err(PlanError::Wrong(mut told)) if named.is_none() => {
                    told.push(format!(
                        "If {id} comes from another source, name that one with source."
                    ));
                    return Err(PlanError::Wrong(told));
                }
                read => read?,
            };
            for entry in index.packages.iter().filter(|entry| entry.id == id) {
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
            (None, _) if versions.is_empty() => Err(wrong(format!("No source has an app {id}."))),
            (None, _) => Err(wrong(format!(
                "{id} {version} is in no source. There is: {}.",
                versions.join(", ")
            ))),
        }
    }

    pub(super) async fn candidate(
        &mut self,
        standing: &Standing,
        (id, wanted): (&str, &WantedApp),
    ) -> Result<Candidate, PlanError> {
        let active = standing.active().find(|row| row.plugin == id);
        if let Some(row) = active.filter(|row| row.version == wanted.version) {
            return stored(row);
        }
        let record = standing.app(id);
        let source = record.and_then(|found| found.source_registry_id.as_deref());
        let source = wanted.source.as_deref().or(source);
        let offered = self.offered((id, Some(&wanted.version)), source).await?;
        let package = self.package(&offered).await?;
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
    if reach.as_ref().is_some_and(|reach| !reach.reaches(id)) {
        return Err(acloud_base::Error::Forbidden.into());
    }
    let tells_why = reach.is_none_or(|reach| reach.may(Ability::WriteSources));
    let known = registries::list(c).await?;
    let standing = Standing::read(&mut tx).await?;
    drop(tx);
    let active = standing.active().find(|row| row.plugin == id);
    if let Some(row) = active.filter(|row| version.is_none_or(|version| row.version == version)) {
        return Ok(stored(row)?.manifest);
    }
    let found = sources(known, &BTreeMap::new()).map_err(PlanError::Wrong)?;
    let mut shelves = Shelves::new(at, &found.all, tells_why);
    let source = standing
        .app(id)
        .and_then(|found| found.source_registry_id.as_deref());
    let offered = shelves.offered((id, version), source).await?;
    Ok(shelves.package(&offered).await?.manifest)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_is_held_only_with_its_address_its_key_and_the_trust() {
        let key = "ab".repeat(32);
        let wanted = |url: &str, key: &str| WantedSource {
            name: "Own".to_owned(),
            url: url.to_owned(),
            public_key: key.to_owned(),
        };
        let address = "https://apps.example.org/index.json";
        let with_access = "https://me:secret@apps.example.org/index.json";
        let known = new_source("own", &wanted(with_access, &key));
        let held = |known: &PluginRegistry, trusted: &[String], one: WantedSource| {
            let all = WantedState {
                sources: BTreeMap::from([("own".to_owned(), one)]),
                ..WantedState::default()
            };
            require_held(std::slice::from_ref(known), trusted, &all)
        };
        let trusted = [key.clone()];

        assert!(held(&known, &trusted, wanted(address, &key.to_uppercase())).is_ok());
        assert!(held(&known, &[], wanted(address, &key)).is_err());
        assert!(held(&known, &trusted, wanted("https://other.example.org", &key)).is_err());
        assert!(held(&known, &trusted, wanted(address, &"cd".repeat(32))).is_err());
        let off = PluginRegistry {
            enabled: false,
            ..known.clone()
        };
        let refused = held(&off, &trusted, wanted(address, &key));
        let refused = refused.expect_err("a source that is off").to_string();
        assert!(!refused.contains("secret"), "{refused}");
    }
}
