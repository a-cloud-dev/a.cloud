use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result, read_toml};

const RECORD: &str = "site/built.toml";

#[derive(Deserialize, Serialize)]
pub struct Built {
    pub version: String,
    pub scopes: Vec<String>,
    #[serde(default)]
    pub ports: Vec<Port>,
    #[serde(default)]
    pub works_with: Vec<String>,
}

#[derive(Deserialize, Serialize)]
pub struct Port {
    pub port: u16,
    pub encryption: String,
}

#[derive(Deserialize)]
struct Manifest {
    id: String,
    version: String,
    capabilities: Capabilities,
    #[serde(default)]
    ports: Vec<Port>,
    #[serde(default)]
    peers: Peers,
}

#[derive(Deserialize)]
struct Capabilities {
    scopes: Vec<String>,
}

#[derive(Default, Deserialize)]
struct Peers {
    #[serde(default)]
    optional: Vec<String>,
}

pub fn read(root: &Path) -> Result<BTreeMap<String, Built>> {
    read_toml(&root.join(RECORD))
}

pub fn record(root: &Path, folder: &Path) -> Result<()> {
    let mut all = BTreeMap::new();
    let listed =
        std::fs::read_dir(folder).map_err(|cause| Error::about(folder.display(), cause))?;
    for entry in listed {
        let entry = entry.map_err(|cause| Error::about(folder.display(), cause))?;
        let manifest: Manifest = read_toml(&entry.path())?;
        let built = Built {
            version: manifest.version,
            scopes: manifest.capabilities.scopes,
            ports: manifest.ports,
            works_with: manifest.peers.optional,
        };
        all.insert(manifest.id, built);
    }
    let text = toml::to_string(&all).map_err(|cause| Error::about(RECORD, cause))?;
    std::fs::write(root.join(RECORD), text).map_err(|cause| Error::about(RECORD, cause))
}
