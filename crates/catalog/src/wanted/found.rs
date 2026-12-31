use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{WantedSource, WantedState};
use acloud_apps::registries::without_secrets;
use acloud_apps::{ComponentImport, InstalledComponent, PluginRegistry};
use acloud_plugins::offers::is_beyond;
use acloud_plugins::{PluginManifest, require_public_key};
use serde_json::json;

use super::PlanError;
use crate::choice::Offered;
use crate::package::Package;

pub(super) struct Candidate {
    pub(super) id: String,
    pub(super) manifest: PluginManifest,
    pub(super) source: Option<String>,
    pub(super) digest: String,
    pub(super) imports: Vec<ComponentImport>,
    pub(super) exports: Vec<String>,
    pub(super) code: Found,
}

pub(super) enum Found {
    Stored(Box<InstalledComponent>),
    New(Box<Offered>, Box<Package>),
}

pub(super) fn wrong(sentence: String) -> PlanError {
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

pub(super) fn stored(row: &InstalledComponent) -> Result<Candidate, PlanError> {
    let manifest = serde_json::from_value(row.manifest.clone());
    let unreadable = |_| wrong(format!("The stored package of {} is damaged.", row.plugin));
    Ok(Candidate {
        id: row.plugin.clone(),
        source: None,
        manifest: manifest.map_err(unreadable)?,
        digest: row.digest.clone(),
        imports: row.imports.clone(),
        exports: row.exports.clone(),
        code: Found::Stored(Box::new(row.clone())),
    })
}

pub(super) fn unpacked(offered: Offered, package: Package) -> Result<Candidate, PlanError> {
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
        source: Some(offered.registry.id.clone()),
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
