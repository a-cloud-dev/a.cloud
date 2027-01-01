use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::artwork::Artwork;
use crate::ids::is_free_id;
use crate::listing::Listing;
use crate::manifest_sections::{ConnectSection, LookupsSection, PortSection};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPackageEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_acloud: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_cat")]
    pub category: String,
    #[serde(default = "default_rt")]
    pub runtime: String,
    #[serde(default = "default_zone")]
    pub min_zone: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub http_hosts: Vec<String>,
    #[serde(default)]
    pub ports: Vec<PortSection>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub connects: BTreeMap<String, ConnectSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lookups: Option<LookupsSection>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(flatten)]
    pub listing: Listing,
    #[serde(default)]
    pub artwork: Vec<Artwork>,
    #[serde(default)]
    pub video_url: Option<String>,
    pub download_url: String,
    pub sha256: String,
    pub signature_ed25519: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "authors::or_unusable"
    )]
    pub author_signature: Option<AuthorSignature>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryIndex {
    #[serde(default)]
    pub packages: Vec<RegistryPackageEntry>,
    #[serde(default)]
    pub highlighted: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub withdrawn: Vec<WithdrawnEntry>,
    #[serde(
        default,
        rename = "keyChanges",
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "authors::each_readable"
    )]
    pub key_changes: Vec<KeyChange>,
}

impl RegistryIndex {
    #[must_use]
    pub fn with_sound_names(self) -> (Self, Vec<String>) {
        let mut known = BTreeSet::new();
        let mut problems = Vec::new();
        let mut packages = Vec::new();
        for entry in self.packages {
            if !is_free_id(&entry.id) {
                problems.push(format!("{}: this cannot be the name of an app", entry.id));
            } else if known.insert((entry.id.clone(), entry.version.clone())) {
                packages.push(entry);
            } else {
                problems.push(format!(
                    "{}: the registry lists version {} twice",
                    entry.id, entry.version
                ));
            }
        }
        packages.sort_by_cached_key(|entry| {
            let version = Version::parse(&entry.version).ok();
            (entry.id.clone(), Reverse(version))
        });
        let mut withdrawn = Vec::new();
        for entry in self.withdrawn {
            if is_free_id(&entry.id) {
                withdrawn.push(entry);
            } else {
                problems.push(format!("{}: this cannot be the name of an app", entry.id));
            }
        }
        let sound = Self {
            packages,
            withdrawn,
            ..self
        };
        (sound, problems)
    }

    #[must_use]
    pub fn checked(self) -> (Self, Vec<String>) {
        let (named, mut problems) = self.with_sound_names();
        let (key_changes, forged): (Vec<_>, Vec<_>) =
            named.key_changes.into_iter().partition(KeyChange::is_sound);
        let forged = forged.iter().map(|one| {
            let id = &one.id;
            format!("{id}: the change of the author's key is not valid")
        });
        problems.extend(forged);
        let sound = Self {
            key_changes,
            ..named
        };
        (sound, problems)
    }
}

fn default_cat() -> String {
    "productivity".to_owned()
}

fn default_rt() -> String {
    "wasm".to_owned()
}

fn default_zone() -> String {
    "vpn".to_owned()
}

mod authors;
mod client;
mod token;
mod transport;
mod withdrawn;

pub use authors::{AuthorSignature, KeyChange};
pub use client::{FetchIndexResult, RegistryClient};
pub use token::{RegistryToken, TokenFault};
pub use withdrawn::WithdrawnEntry;
