use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{BeginApp, BeginOffer, BeginTakes, Begins, InstalledApp};
use acloud_apps::LiveBegins;
use acloud_core::Cloud;
use acloud_platform::{FileOpeners, OpenDefault};
use acloud_plugins::{BeginsSection, Taken};
use acloud_runtime::Caller;

use crate::services::opening::{AppList, app_list, failed, read};

pub(crate) struct Beginning {
    pub app: InstalledApp,
    pub begins: Vec<BeginsSection>,
}

impl Beginning {
    pub fn section(&self, what: &str) -> Option<&BeginsSection> {
        self.begins.iter().find(|one| one.what == what)
    }
}

fn offered(mut section: BeginsSection, has_files: bool) -> Option<BeginsSection> {
    let withheld = section
        .file_field()
        .filter(|(_, taken)| *taken == Taken::Files && !has_files)
        .map(|(name, _)| name.to_owned());
    if let Some(name) = withheld {
        section.takes.remove(&name);
        if section.needs.contains(&name) {
            return None;
        }
    }
    Some(section)
}

fn beginning(app: InstalledApp, live: &LiveBegins) -> laravel::Result<Beginning> {
    let begins = read(&live.begins)?
        .into_iter()
        .filter_map(|section| offered(section, live.has_files))
        .collect();
    Ok(Beginning { app, begins })
}

pub(crate) async fn beginnings(
    cloud: &Cloud,
    caller: Caller,
    listed: &AppList,
    language: &'static str,
) -> laravel::Result<Vec<Beginning>> {
    let served = cloud.served.table(caller.scope.as_str()).await;
    let served = served.map_err(|error| laravel::Error::new(500, error))?;
    if served.begins.is_empty() {
        return Ok(Vec::new());
    }
    let mut apps = app_list(cloud, Some(caller), listed, language).await?;
    let mut found = Vec::new();
    for one in &served.begins {
        if let Some(index) = apps.iter().position(|app| app.id == one.plugin_id) {
            found.push(beginning(apps.swap_remove(index), one)?);
        }
    }
    Ok(found)
}

const fn taken(kind: Taken) -> BeginTakes {
    match kind {
        Taken::Line => BeginTakes::Line,
        Taken::Text => BeginTakes::Text,
        Taken::Moment => BeginTakes::Moment,
        Taken::People => BeginTakes::People,
        Taken::Link => BeginTakes::Link,
        Taken::Files => BeginTakes::Files,
        Taken::Copies => BeginTakes::Copies,
    }
}

pub(crate) fn name_of(names: &BTreeMap<String, String>, language: &str) -> String {
    let name = names.get(language).or_else(|| names.get("en"));
    name.cloned().unwrap_or_default()
}

fn offer(section: BeginsSection, language: &str) -> BeginOffer {
    BeginOffer {
        name: name_of(&section.names, language),
        what: section.what,
        icon: section.icon,
        path: section.path,
        takes: section
            .takes
            .into_iter()
            .map(|(name, kind)| (name, taken(kind)))
            .collect(),
        needs: section.needs,
    }
}

fn defaults(found: &[Beginning], mut chosen: Vec<OpenDefault>) -> BTreeMap<String, String> {
    let offered: BTreeSet<(&str, &str)> = found
        .iter()
        .flat_map(|one| {
            let words = one.begins.iter().map(|section| section.what.as_str());
            words.map(|what| (what, one.app.id.as_str()))
        })
        .collect();
    chosen.sort_by_key(|one| !one.is_for_all);
    chosen
        .iter()
        .filter_map(|one| Some((one.begins()?, one.plugin_id.as_str())))
        .filter(|one| offered.contains(one))
        .map(|(what, app)| (what.to_owned(), app.to_owned()))
        .collect()
}

pub(crate) async fn shared(
    cloud: &Cloud,
    caller: Option<Caller>,
    person: i64,
    listed: &AppList,
    language: &'static str,
) -> laravel::Result<Begins> {
    let nothing = Begins {
        apps: Vec::new(),
        defaults: BTreeMap::new(),
    };
    let Some(caller) = caller else {
        return Ok(nothing);
    };
    let tenant = caller.tenant.as_str().to_owned();
    let found = beginnings(cloud, caller, listed, language).await?;
    if found.is_empty() {
        return Ok(nothing);
    }
    let chosen = FileOpeners::new(cloud.db.clone())
        .defaults(&tenant, person)
        .await
        .map_err(failed)?;
    let defaults = defaults(&found, chosen);
    let apps = found
        .into_iter()
        .map(|one| BeginApp {
            id: one.app.id,
            name: one.app.name,
            logo: one.app.logo,
            offers: one
                .begins
                .into_iter()
                .map(|section| offer(section, language))
                .collect(),
        })
        .collect();
    Ok(Begins { apps, defaults })
}
