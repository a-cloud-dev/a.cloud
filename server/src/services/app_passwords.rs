use std::collections::BTreeSet;

use acloud_api::{AppPasswordTarget, AppTokenView};
use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_base::Error;
use acloud_catalog::name_of;
use acloud_core::Cloud;
use acloud_core::tokens::AppToken;

use crate::support::views;

async fn target(cloud: &Cloud, id: &str, language: &str) -> Result<AppPasswordTarget, Error> {
    Ok(AppPasswordTarget {
        id: id.to_owned(),
        name: name_of(&mut *cloud.connection().await?, id, language).await?,
    })
}

pub(crate) async fn targets(
    cloud: &Cloud,
    language: &str,
) -> Result<Vec<AppPasswordTarget>, Error> {
    let parts =
        acloud_apps::permanent_parts(&mut *cloud.connection().await?, DEFAULT_COMPONENT_SCOPE)
            .await?;
    let served = cloud.served.table(DEFAULT_COMPONENT_SCOPE).await?;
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

pub fn phone_link(server: &str, username: &str, secret: &str) -> String {
    let server = server.trim_end_matches('/');

    format!("nc://login/user:{username}&password:{secret}&server:{server}")
}

#[cfg(test)]
mod tests {
    use super::phone_link;

    #[test]
    fn the_code_reads_as_the_nextcloud_server_writes_it() {
        assert_eq!(
            phone_link("https://cloud.example.com/", "alice", "Abc123"),
            "nc://login/user:alice&password:Abc123&server:https://cloud.example.com"
        );
    }
}
