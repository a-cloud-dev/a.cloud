use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::artwork::Artwork;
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
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryIndex {
    #[serde(default)]
    pub packages: Vec<RegistryPackageEntry>,
    #[serde(default)]
    pub highlighted: Option<String>,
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

mod client;
mod token;
mod transport;

pub use client::{FetchIndexResult, RegistryClient};
pub use token::{RegistryToken, TokenFault};
