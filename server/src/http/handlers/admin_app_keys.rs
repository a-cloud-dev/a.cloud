use acloud_api::AdminSecretView;
use acloud_core::Cloud;
use acloud_core::plugins::{DEFAULT_COMPONENT_SCOPE, InstalledPlugin};

use crate::http::Result;
use crate::services::store::catalog;

pub(crate) async fn listed(
    cloud: &Cloud,
    record: &InstalledPlugin,
) -> Result<(Vec<AdminSecretView>, Vec<String>)> {
    let Some(manifest) = catalog::manifest_of(record) else {
        return Ok((Vec::new(), Vec::new()));
    };
    let sent_to = cloud
        .plugins
        .component_secret_hosts(DEFAULT_COMPONENT_SCOPE, &record.id)
        .await?;
    let secrets = manifest
        .secrets
        .into_iter()
        .map(|(name, label)| AdminSecretView {
            sent_to: sent_to.get(&name).cloned(),
            name,
            label,
        })
        .collect();
    let mut hosts = manifest.capabilities.http;
    for server in cloud
        .plugins
        .component_servers(DEFAULT_COMPONENT_SCOPE, &record.id)
        .await?
    {
        if !hosts.contains(&server.host) {
            hosts.push(server.host);
        }
    }
    Ok((secrets, hosts))
}
