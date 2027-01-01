use std::collections::BTreeMap;

use acloud_rights::FREE_INTERFACES;
use serde::Serialize;

use crate::apps::{self, App, Known};
use crate::config::Config;
use crate::error::{Error, Result};

const OTHER: &str = "other";

#[derive(Serialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub url: String,
    pub sign: String,
    apps: Vec<String>,
}

#[derive(Serialize)]
struct Signed<'a> {
    registry: &'a str,
    key: &'a str,
    generated_at: i64,
    language: &'a str,
    built: BTreeMap<&'a str, &'a str>,
    categories: BTreeMap<&'a str, &'a str>,
    shelves: Vec<&'a str>,
    other: String,
    rights: BTreeMap<&'static str, Known>,
    free: [&'static str; FREE_INTERFACES.len()],
    order: Vec<&'a str>,
    and: String,
    app_says: String,
}

pub fn categories(config: &Config, apps: &[App]) -> Result<Vec<Category>> {
    let mut found: Vec<Category> = Vec::new();
    for app in apps {
        if let Some(known) = found.iter_mut().find(|one| one.id == app.category) {
            known.apps.push(app.id.clone());
            continue;
        }
        let word = |kind: &str| {
            let own = config.word(&format!("{kind}_{}", app.category));
            own.or_else(|_| config.word(&format!("{kind}_{OTHER}")))
        };
        found.push(Category {
            name: word("category")?,
            url: format!("{}apps/category/{}/", config.settings.base, app.category),
            sign: word("sign")?,
            id: app.category.clone(),
            apps: vec![app.id.clone()],
        });
    }
    found.sort_by_key(|category| std::cmp::Reverse(category.apps.len()));
    Ok(found)
}

pub fn signed(
    config: &Config,
    apps: &[App],
    shelves: &[Category],
    generated_at: i64,
) -> Result<String> {
    let settings = &config.settings;
    let words = config.words.iter().filter_map(|(name, word)| {
        let id = name.strip_prefix("category_")?;
        Some((id, word.as_str()?))
    });
    let signed = Signed {
        registry: &settings.registry,
        key: &settings.registry_key,
        generated_at,
        language: &settings.language,
        built: apps
            .iter()
            .map(|app| (app.id.as_str(), app.version.as_str()))
            .collect(),
        categories: words.collect(),
        shelves: shelves.iter().map(|one| one.id.as_str()).collect(),
        other: config.word(&format!("category_{OTHER}"))?,
        rights: apps::known(config)?,
        free: FREE_INTERFACES,
        order: config
            .rights
            .iter()
            .flat_map(|group| group.of.iter().map(String::as_str))
            .collect(),
        and: config.word("and")?,
        app_says: config.word("app_says")?,
    };
    serde_json::to_string(&signed).map_err(|cause| Error::about("apps.json", cause))
}
