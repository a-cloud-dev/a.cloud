use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use acloud_api::{AdminServerNeedView, AdminServerReach, AdminServerView};
use acloud_apps::{DEFAULT_COMPONENT_SCOPE, InstalledPlugin};
use acloud_base::net::{Reach, reach_of};
use acloud_core::Cloud;
use acloud_outbound::{Policy, Refused};
use acloud_platform::{ApprovedServer, servers};
use futures_util::future::join_all;

use crate::http::Result;
use crate::services::store::catalog;

const RESOLVED_WITHIN: Duration = Duration::from_secs(2);

async fn led_to(host: &str, port: u16) -> (Vec<IpAddr>, AdminServerReach) {
    let policy = Policy::chosen_by_an_administrator();
    match tokio::time::timeout(RESOLVED_WITHIN, policy.resolve(host, port)).await {
        Ok(Ok(found)) => {
            let mut addresses: Vec<IpAddr> = found.iter().map(SocketAddr::ip).collect();
            addresses.sort();
            addresses.dedup();
            let reach = shown(reach_of(&addresses));
            (addresses, reach)
        }
        Ok(Err(Refused::Inside)) => (Vec::new(), AdminServerReach::Never),
        _ => (Vec::new(), AdminServerReach::Unresolved),
    }
}

fn shown(reach: Reach) -> AdminServerReach {
    match reach {
        Reach::Internet => AdminServerReach::Internet,
        Reach::OwnNetwork => AdminServerReach::OwnNetwork,
        Reach::Never => AdminServerReach::Never,
        Reach::Unresolved => AdminServerReach::Unresolved,
    }
}

async fn viewed(entry: &ApprovedServer) -> Option<AdminServerView> {
    let port = u16::try_from(entry.port).ok()?;
    let (addresses, reach) = led_to(&entry.host, port).await;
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
