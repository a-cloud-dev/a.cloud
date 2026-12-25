use acloud_api::AdminSecretView;
use acloud_core::Cloud;
use acloud_core::plugins::{DEFAULT_COMPONENT_SCOPE, InstalledPlugin};

use crate::http::Result;
use crate::services::store::catalog;

pub(crate) async fn listed(
    cloud: &Cloud,
    record: &InstalledPlugin,
    language: &str,
) -> Result<(Vec<AdminSecretView>, Vec<String>)> {
    let Some(manifest) = catalog::manifest_of(record) else {
        return Ok((Vec::new(), Vec::new()));
    };
    let sent_to = cloud
        .plugins
        .component_secret_hosts(DEFAULT_COMPONENT_SCOPE, &record.id)
        .await?;
    let typed = manifest
        .secrets
        .into_iter()
        .map(|(name, label)| (name, label, false));
    let typed_signing = manifest.signing.into_iter();
    let typed_signing = typed_signing.filter(|(_, section)| section.kind.is_none());
    let signing = typed_signing.map(|(name, section)| {
        let said = section.why.get(language).or_else(|| section.why.get("en"));
        let label = said.cloned().unwrap_or_else(|| name.clone());
        (name, label, true)
    });
    let secrets = typed
        .chain(signing)
        .map(|(name, label, is_signing)| AdminSecretView {
            sent_to: sent_to.get(&name).cloned(),
            name,
            label,
            is_signing,
        })
        .collect();
    let mut hosts = manifest.capabilities.http;
    for server in cloud
        .plugins
        .component_servers(DEFAULT_COMPONENT_SCOPE, &record.id)
        .await?
    {
        let address = server.authority();
        if !hosts.contains(&address) {
            hosts.push(address);
        }
    }
    Ok((secrets, hosts))
}
