use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{InstalledApp, OpenerApp, OpenerCreate, Openers};
use acloud_apps::LiveOpener;
use acloud_core::Cloud;
use acloud_platform::{FileOpeners, OpenDefault};
use acloud_plugins::{CreatesSection, OpensSection};
use acloud_rights::Error as CapabilityError;
use acloud_runtime::Caller;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use tokio::sync::OnceCell;

use crate::http::middleware::inertia::installed_apps;
use crate::support::plugin_page;

pub(crate) struct Opening {
    pub app: InstalledApp,
    pub opens: Vec<OpensSection>,
    pub creates: Vec<CreatesSection>,
    pub assets_digest: Option<String>,
}

impl Opening {
    pub fn sections_for<'a>(
        &'a self,
        extension: &'a str,
        mime: &'a str,
    ) -> impl Iterator<Item = &'a OpensSection> {
        self.opens.iter().filter(move |one| {
            one.extensions.iter().any(|own| own == extension)
                || one.types.iter().any(|own| own == mime)
        })
    }
}

pub(crate) fn extension_of(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => extension.to_ascii_lowercase(),
        _ => String::new(),
    }
}

fn failed(error: CapabilityError) -> laravel::Error {
    laravel::Error::new(500, error)
}

fn read<T: DeserializeOwned>(value: &serde_json::Value) -> laravel::Result<Vec<T>> {
    Vec::deserialize(value).map_err(|error| laravel::Error::new(500, error))
}

fn opening(app: InstalledApp, live: &LiveOpener) -> laravel::Result<Opening> {
    Ok(Opening {
        app,
        opens: read(&live.opens)?,
        creates: read(&live.creates)?,
        assets_digest: live.assets_digest.clone(),
    })
}

pub(crate) type AppList = OnceCell<Vec<InstalledApp>>;

pub(crate) async fn app_list(
    cloud: &Cloud,
    caller: Option<Caller>,
    listed: &AppList,
    language: &'static str,
) -> laravel::Result<Vec<InstalledApp>> {
    let apps = listed
        .get_or_try_init(|| installed_apps(cloud, caller, language))
        .await?;
    Ok(apps.clone())
}

pub(crate) async fn openings(
    cloud: &Cloud,
    caller: Caller,
    listed: &AppList,
    language: &'static str,
) -> laravel::Result<Vec<Opening>> {
    let served = cloud.served.table(caller.scope.as_str()).await;
    let served = served.map_err(|error| laravel::Error::new(500, error))?;
    if served.openers.is_empty() {
        return Ok(Vec::new());
    }
    let mut apps = app_list(cloud, Some(caller), listed, language).await?;
    let mut found = Vec::new();
    for one in &served.openers {
        if let Some(index) = apps.iter().position(|app| app.id == one.plugin_id) {
            found.push(opening(apps.swap_remove(index), one)?);
        }
    }
    Ok(found)
}

fn defaults(found: &[Opening], mut chosen: Vec<OpenDefault>) -> BTreeMap<String, String> {
    let allowed: BTreeSet<&str> = found.iter().map(|one| one.app.id.as_str()).collect();
    chosen.sort_by_key(|one| !one.is_for_all);
    chosen
        .into_iter()
        .filter(|one| allowed.contains(one.plugin_id.as_str()))
        .map(|one| (one.extension, one.plugin_id))
        .collect()
}

fn icon_of(app: &InstalledApp, opens: &[OpensSection], extension: &str) -> Option<String> {
    let section = opens
        .iter()
        .find(|one| one.extensions.iter().any(|own| own == extension))?;
    let href = plugin_page::address(&app.id, &section.path.replace("{file}", "0"))?;
    plugin_page::app_at(&app.apps, &href).map(|entry| entry.icon.clone())
}

fn view(one: Opening) -> OpenerApp {
    let extensions: BTreeSet<String> = one
        .opens
        .iter()
        .flat_map(|section| section.extensions.iter().cloned())
        .collect();
    let types: BTreeSet<String> = one
        .opens
        .iter()
        .flat_map(|section| section.types.iter().cloned())
        .collect();
    let creates = one
        .creates
        .into_iter()
        .map(|create| OpenerCreate {
            icon: icon_of(&one.app, &one.opens, &create.extension),
            extension: create.extension,
            names: create.names,
        })
        .collect();
    OpenerApp {
        id: one.app.id,
        name: one.app.name,
        logo: one.app.logo,
        extensions: extensions.into_iter().collect(),
        types: types.into_iter().collect(),
        creates,
    }
}

pub(crate) async fn shared(
    cloud: &Cloud,
    caller: Option<Caller>,
    person: Option<i64>,
    listed: &AppList,
    language: &'static str,
) -> laravel::Result<Openers> {
    let (Some(caller), Some(person)) = (caller, person) else {
        return Ok(Openers {
            apps: Vec::new(),
            defaults: BTreeMap::new(),
        });
    };
    let tenant = caller.tenant.as_str().to_owned();
    let found = openings(cloud, caller, listed, language).await?;
    let chosen = if found.is_empty() {
        Vec::new()
    } else {
        FileOpeners::new(cloud.db.clone())
            .defaults(&tenant, person)
            .await
            .map_err(failed)?
    };
    let defaults = defaults(&found, chosen);
    Ok(Openers {
        apps: found.into_iter().map(view).collect(),
        defaults,
    })
}
