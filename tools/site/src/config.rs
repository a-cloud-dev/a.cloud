use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::error::{Error, Result, read_toml};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub base: String,
    pub address: String,
    pub language: String,
    pub registry: Option<String>,
    pub categories_from: usize,
    pub highlight: String,
    pub allowed_example: String,
    pub strip: Vec<Shown>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shown {
    pub app: String,
    pub picture: String,
    pub says: String,
    pub own: Option<Own>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub name: String,
    pub icon: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Menu {
    pub part: Vec<Part>,
    pub left_out: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub id: String,
    pub title: String,
    pub sign: String,
    pub summary: String,
    pub group: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub title: String,
    #[serde(default)]
    pub is_folded: bool,
    pub page: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub path: String,
    pub from: String,
    pub title: Option<String>,
    pub lead: Option<String>,
    #[serde(default)]
    pub starts: Vec<String>,
    #[serde(default)]
    pub picture: Vec<Beside>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beside {
    pub under: String,
    pub file: String,
    pub alt: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AllRights {
    group: Vec<Rights>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rights {
    pub id: String,
    pub sign: String,
    pub of: Vec<String>,
}

pub struct Config {
    pub settings: Settings,
    pub menu: Menu,
    pub words: toml::Table,
    pub rights: Vec<Rights>,
}

impl Config {
    pub fn read(root: &Path) -> Result<Self> {
        let site = root.join("site");
        let settings: Settings = read_toml(&site.join("site.toml"))?;
        let words = read_toml(&site.join(format!("words/{}.toml", settings.language)))?;
        Ok(Self {
            settings,
            words,
            menu: read_toml(&site.join("menu.toml"))?,
            rights: read_toml::<AllRights>(&site.join("rights.toml"))?.group,
        })
    }

    pub fn word(&self, name: &str) -> Result<String> {
        let found = self.words.get(name).and_then(toml::Value::as_str);
        found
            .map(str::to_owned)
            .ok_or_else(|| Error::about("the words of the site miss", name))
    }
}
