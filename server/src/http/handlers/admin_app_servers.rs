use std::net::IpAddr;
use std::time::Duration;

use acloud_api::{AdminServerNeedView, AdminServerReach, AdminServerView};
use acloud_core::Cloud;
use acloud_core::capabilities::{ApprovedServer, servers};
use acloud_core::net::{Reach, reach_of};
use acloud_core::plugins::{DEFAULT_COMPONENT_SCOPE, InstalledPlugin};
use futures_util::future::join_all;

use crate::http::Result;
use crate::services::store::catalog;

const RESOLVED_WITHIN: Duration = Duration::from_secs(2);

async fn addresses_of(host: &str) -> Vec<IpAddr> {
    let lookup = tokio::net::lookup_host((host, 0));
    let Ok(Ok(found)) = tokio::time::timeout(RESOLVED_WITHIN, lookup).await else {
        return Vec::new();
    };
    let mut addresses: Vec<IpAddr> = found.map(|address| address.ip()).collect();
    addresses.sort();
    addresses.dedup();
    addresses
}

async fn viewed(entry: &ApprovedServer) -> Option<AdminServerView> {
    let port = u16::try_from(entry.port).ok()?;
    let addresses = addresses_of(&entry.host).await;
    let reach = match reach_of(&addresses) {
        Reach::Internet => AdminServerReach::Internet,
        Reach::OwnNetwork => AdminServerReach::OwnNetwork,
        Reach::Never => AdminServerReach::Never,
        Reach::Unresolved => AdminServerReach::Unresolved,
    };
    Some(AdminServerView {
        host: entry.host.clone(),
        port,
        in_network: entry.in_network,
        has_own_authority: entry.ca.is_some(),
        addresses: addresses.iter().map(IpAddr::to_string).collect(),
        reach,
    })
}

pub(crate) async fn listed(
    cloud: &Cloud,
    record: &InstalledPlugin,
    language: &str,
) -> Result<Vec<AdminServerNeedView>> {
    let Some(manifest) = catalog::manifest_of(record) else {
        return Ok(Vec::new());
    };
    let entered = servers::approved(
        &mut *cloud.connection().await?,
        (DEFAULT_COMPONENT_SCOPE, &record.id),
    )
    .await?;
    let views = join_all(entered.iter().map(viewed)).await;
    let needs = manifest
        .servers
        .into_iter()
        .map(|(name, need)| {
            let why = need.why.get(language).or_else(|| need.why.get("en"));
            let entries = entered
                .iter()
                .zip(&views)
                .filter(|(entry, _)| entry.need == name)
                .filter_map(|(_, view)| view.clone())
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
