mod fetch;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::config::Settings;
use crate::error::{Error, Result};

const INDEX: &str = "index.json";
const SIGNATURE: &str = "index.json.sig";
const KEPT: &str = "target/site-sources/registry";
const LONGEST_ID: usize = 64;

pub type Translated = BTreeMap<String, String>;
type Number = (u64, u64, u64);

#[derive(Deserialize)]
struct Index {
    packages: Vec<Entry>,
    #[serde(default)]
    withdrawn: Vec<Withdrawn>,
    highlighted: Option<String>,
    #[serde(default)]
    generated_at: i64,
}

#[derive(Deserialize)]
struct Withdrawn {
    id: String,
    versions: Versions,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Versions {
    Named(Vec<String>),
    Every(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub version: String,
    pub category: String,
    pub names: Translated,
    pub summaries: Translated,
    pub descriptions: Translated,
    pub icon: String,
    #[serde(default)]
    pub screenshots: Vec<Screenshot>,
    #[serde(default)]
    pub changelog: Vec<Change>,
    artwork: Vec<Artwork>,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub http_hosts: Vec<String>,
    #[serde(default)]
    pub ports: Vec<Port>,
    #[serde(default)]
    pub connects: BTreeMap<String, Connect>,
    pub lookups: Option<Reason>,
    #[serde(default)]
    pub serves: Vec<Served>,
    #[serde(default)]
    pub signing: BTreeMap<String, Signing>,
    #[serde(default)]
    pub reads_all: Vec<ReadsAll>,
    pub download_url: String,
}

#[derive(Deserialize)]
pub struct Screenshot {
    pub file: String,
    #[serde(default)]
    pub alt: Translated,
}

#[derive(Deserialize)]
pub struct Change {
    pub version: String,
    pub date: String,
    pub entries: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct Artwork {
    path: String,
    sha256: String,
}

#[derive(Deserialize)]
pub struct Port {
    pub port: u16,
    pub encryption: String,
}

#[derive(Deserialize)]
pub struct Connect {
    pub ports: Vec<u16>,
    pub hosts: Hosts,
    pub why: Translated,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Hosts {
    Named(Vec<String>),
    Any(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
pub struct Reason {
    pub why: Translated,
}

#[derive(Deserialize)]
pub struct Served {
    pub path: String,
}

#[derive(Deserialize)]
pub struct Signing {
    pub kind: Option<String>,
    pub why: Translated,
}

#[derive(Deserialize)]
pub struct ReadsAll {
    pub kinds: Vec<String>,
    pub why: Translated,
}

pub struct Registry {
    folder: PathBuf,
    pub entries: Vec<Entry>,
    pub highlighted: Option<String>,
    pub generated_at: i64,
}

impl Registry {
    pub fn open(
        root: &Path,
        settings: &Settings,
        given: Option<&PathBuf>,
        is_offline: bool,
    ) -> Result<Self> {
        let kept = root.join(KEPT);
        let folder = given.unwrap_or(&kept);
        if given.is_none() && !is_offline {
            fetch::list(&settings.registry, folder, |list, signature| {
                verify(list, signature, &settings.registry_key)
            })?;
        }
        let registry = Self::read(folder, settings)?;
        if given.is_none() && !is_offline {
            fetch::pictures(&settings.registry, folder, &registry.missing())?;
        }
        Ok(registry)
    }

    fn read(folder: &Path, settings: &Settings) -> Result<Self> {
        let list = bytes(&folder.join(INDEX))?;
        let signature = bytes(&folder.join(SIGNATURE))?;
        verify(&list, &signature, &settings.registry_key)?;
        let index: Index =
            serde_json::from_slice(&list).map_err(|cause| Error::about(INDEX, cause))?;
        Ok(Self {
            folder: folder.to_path_buf(),
            entries: newest(index.packages, &index.withdrawn)?,
            highlighted: index.highlighted,
            generated_at: index.generated_at,
        })
    }

    fn missing(&self) -> Vec<String> {
        let files = self.entries.iter().flat_map(|entry| {
            let shown = entry.shown();
            shown.map(move |file| (entry, file))
        });
        files
            .filter(|(entry, file)| self.picture(entry, file).is_err())
            .filter(|(_, file)| is_plain(file))
            .map(|(entry, file)| entry.place(file))
            .collect()
    }

    pub fn picture(&self, entry: &Entry, file: &str) -> Result<PathBuf> {
        let place = entry.place(file);
        if !is_plain(file) {
            return Err(Error::about(place, "is no address inside the registry"));
        }
        let signed = entry.artwork.iter().find(|one| one.path == file);
        let signed = signed.ok_or_else(|| Error::about(&place, "is not in the signed list"))?;
        let path = self.folder.join(&place);
        if digest(&bytes(&path)?) != signed.sha256 {
            return Err(Error::about(place, "is not the picture that was signed"));
        }
        Ok(path)
    }
}

impl Entry {
    fn shown(&self) -> impl Iterator<Item = &str> {
        let shots = self.screenshots.iter().map(|shot| shot.file.as_str());
        std::iter::once(self.icon.as_str()).chain(shots)
    }

    fn place(&self, file: &str) -> String {
        format!("{}/{}/{file}", self.id, self.version)
    }
}

impl Withdrawn {
    fn covers(&self, entry: &Entry) -> bool {
        let is_meant = match &self.versions {
            Versions::Named(versions) => versions.contains(&entry.version),
            Versions::Every(_) => true,
        };
        self.id == entry.id && is_meant
    }
}

pub fn number(version: &str) -> Option<Number> {
    let mut parts = version.split('.').map(|part| {
        let is_number = part.bytes().all(|sign| sign.is_ascii_digit());
        is_number.then(|| part.parse().ok()).flatten()
    });
    let found = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(found)
}

fn newest(entries: Vec<Entry>, withdrawn: &[Withdrawn]) -> Result<Vec<Entry>> {
    let mut order = Vec::new();
    let mut found: BTreeMap<String, (Number, Entry)> = BTreeMap::new();
    for entry in entries {
        let number = number(&entry.version).filter(|_| is_id(&entry.id));
        let number = number.ok_or_else(|| {
            Error::about(
                INDEX,
                format!("{:?} is no app", (&entry.id, &entry.version)),
            )
        })?;
        if withdrawn.iter().any(|one| one.covers(&entry)) {
            continue;
        }
        if !order.contains(&entry.id) {
            order.push(entry.id.clone());
        }
        if found
            .get(&entry.id)
            .is_none_or(|(other, _)| *other < number)
        {
            found.insert(entry.id.clone(), (number, entry));
        }
    }
    let in_order = order.iter().filter_map(|id| found.remove(id));
    Ok(in_order.map(|(_, entry)| entry).collect())
}

fn is_id(id: &str) -> bool {
    let is_sign = |sign: u8| sign.is_ascii_lowercase() || sign.is_ascii_digit() || sign == b'-';
    id.len() <= LONGEST_ID
        && id.starts_with(|first: char| first.is_ascii_lowercase())
        && id.bytes().all(is_sign)
}

fn is_plain(path: &str) -> bool {
    let is_sign = |sign: u8| sign.is_ascii_alphanumeric() || b"-_.".contains(&sign);
    path.split('/')
        .all(|part| !part.is_empty() && !part.starts_with('.') && part.bytes().all(is_sign))
}

fn verify(list: &[u8], signature: &[u8], key: &str) -> Result<()> {
    let wrong = || {
        Error::new(format!(
            "{INDEX} does not carry the signature of the registry. Right after a signing the two files can differ for five minutes"
        ))
    };
    let signature = std::str::from_utf8(signature).map_err(|_| wrong())?;
    let signature: [u8; 64] = unhexed(signature.trim()).ok_or_else(wrong)?;
    let key: [u8; 32] =
        unhexed(key).ok_or_else(|| Error::new("registry_key in site/site.toml is no key"))?;
    let key =
        VerifyingKey::from_bytes(&key).map_err(|cause| Error::about("registry_key", cause))?;
    key.verify_strict(list, &Signature::from_bytes(&signature))
        .map_err(|_| wrong())
}

fn unhexed<const SIZE: usize>(text: &str) -> Option<[u8; SIZE]> {
    hex::decode(text).ok()?.try_into().ok()
}

fn digest(content: &[u8]) -> String {
    hex::encode(Sha256::digest(content))
}

fn bytes(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|cause| Error::about(path.display(), cause))
}
