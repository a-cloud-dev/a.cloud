use std::collections::BTreeSet;

use acloud_api::{AppPasswordTarget, AppTokenView};
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use acloud_core::tokens::AppToken;

use crate::services::store::events::name_of;
use crate::support::views;

async fn target(cloud: &Cloud, id: &str, language: &str) -> Result<AppPasswordTarget, Error> {
    Ok(AppPasswordTarget {
        id: id.to_owned(),
        name: name_of(cloud, id, None, language).await?,
    })
}

pub(crate) async fn targets(
    cloud: &Cloud,
    language: &str,
) -> Result<Vec<AppPasswordTarget>, Error> {
    let parts = cloud
        .plugins
        .inventory
        .permanent_parts(DEFAULT_COMPONENT_SCOPE)
        .await?;
    let served = cloud.plugins.served.table(DEFAULT_COMPONENT_SCOPE).await?;
    let answering = served.paths.iter().filter(|path| path.redirect.is_none());
    let apps: BTreeSet<&str> = parts
        .iter()
        .filter(|part| !part.ports.is_empty())
        .map(|part| part.plugin.as_str())
        .chain(answering.map(|path| path.plugin.as_str()))
        .collect();
    let mut found = Vec::with_capacity(apps.len());
    for app in apps {
        found.push(target(cloud, app, language).await?);
    }
    Ok(found)
}

pub(crate) async fn view(
    cloud: &Cloud,
    token: &AppToken,
    language: &str,
) -> Result<AppTokenView, Error> {
    let app = match &token.plugin_id {
        Some(id) => Some(target(cloud, id, language).await?),
        None => None,
    };
    Ok(views::token(token, app))
}
