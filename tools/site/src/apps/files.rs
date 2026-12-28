use std::collections::BTreeMap;

use serde::Deserialize;

pub type Translated = BTreeMap<String, String>;

#[derive(Deserialize)]
pub struct Listing {
    pub category: String,
    pub icon: String,
    pub names: Translated,
    pub summaries: Translated,
    pub descriptions: Translated,
    #[serde(default)]
    pub screenshots: Vec<Screenshot>,
    #[serde(default)]
    pub changelog: Vec<Change>,
}

#[derive(Deserialize)]
pub struct Screenshot {
    pub file: String,
    pub alt: Translated,
}

#[derive(Deserialize)]
pub struct Change {
    pub version: String,
    pub date: String,
    pub entries: BTreeMap<String, Vec<String>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub opens: Vec<Opens>,
    pub serves: Vec<Serve>,
    pub fetch: Fetch,
    pub connects: BTreeMap<String, Connect>,
    pub lookups: Option<Reason>,
    pub servers: BTreeMap<String, Reason>,
    pub signing: BTreeMap<String, Signing>,
    pub settings: BTreeMap<String, Setting>,
}

#[derive(Deserialize)]
pub struct Opens {
    pub extensions: Vec<String>,
}

#[derive(Deserialize)]
pub struct Serve {
    pub path: String,
    pub name: Translated,
}

#[derive(Default, Deserialize)]
pub struct Fetch {
    pub hosts: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Hosts {
    Named(Vec<String>),
    Any(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
pub struct Connect {
    pub ports: Vec<u16>,
    pub hosts: Hosts,
    pub why: Translated,
}

#[derive(Deserialize)]
pub struct Reason {
    pub why: Translated,
}

#[derive(Deserialize)]
pub struct Signing {
    pub why: Translated,
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Deserialize)]
pub struct Setting {
    pub name: Translated,
    #[serde(default)]
    pub hint: Translated,
    #[serde(default)]
    pub required: bool,
}

#[derive(Deserialize)]
pub struct Package {
    pub package: Named,
}

#[derive(Deserialize)]
pub struct Named {
    pub version: String,
}
