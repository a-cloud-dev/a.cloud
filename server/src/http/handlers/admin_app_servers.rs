use acloud_api::{AdminServerNeedView, AdminServerView};
use acloud_core::Cloud;
use acloud_core::plugins::{DEFAULT_COMPONENT_SCOPE, InstalledPlugin};

use crate::http::Result;
use crate::services::store::catalog;

pub(crate) async fn listed(
    cloud: &Cloud,
    record: &InstalledPlugin,
    language: &str,
) -> Result<Vec<AdminServerNeedView>> {
    let Some(manifest) = catalog::manifest_of(record) else {
        return Ok(Vec::new());
    };
    let entered = cloud
        .plugins
        .component_servers(DEFAULT_COMPONENT_SCOPE, &record.id)
        .await?;
    let needs = manifest
        .servers
        .into_iter()
        .map(|(name, need)| {
            let why = need.why.get(language).or_else(|| need.why.get("en"));
            let entries = entered
                .iter()
                .filter(|entry| entry.need == name)
                .filter_map(|entry| {
                    Some(AdminServerView {
                        host: entry.host.clone(),
                        port: u16::try_from(entry.port).ok()?,
                        in_network: entry.in_network,
                        has_own_authority: entry.ca.is_some(),
                    })
                })
                .collect();
            AdminServerNeedView {
                why: why.cloned().unwrap_or_default(),
                many: need.many,
                name,
                entries,
            }
        })
        .collect();
    Ok(needs)
}
