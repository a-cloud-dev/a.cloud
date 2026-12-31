use std::sync::LazyLock;

use acloud_catalog::{At, Catalog, Examined, HostSide, Intact, Seen};
use acloud_core::Cloud;
use acloud_plugins::RegistryClient;
use axum::http::HeaderMap;

use super::component_runtime::{AppKeyVault, Engine};
use crate::config::kept_ports;
use crate::support::language;

pub(crate) const SEAL: &str = include_str!("../../resources/js/remote/surface/seal.js");

pub(crate) static HOST: LazyLock<HostSide> = LazyLock::new(|| HostSide {
    interfaces: acloud_platform::host_interfaces(),
    page_head: SEAL,
    examined: Examined::default(),
    intact: Intact::default(),
});

pub(crate) fn at<'a>(cloud: &'a Cloud, client: &'a RegistryClient) -> At<'a> {
    At {
        db: &cloud.base,
        blobs: &cloud.blobs,
        client,
        vault: &AppKeyVault,
        host: &HOST,
        kept_ports: kept_ports(),
    }
}

pub(crate) async fn load_for(
    cloud: &Cloud,
    runtime: &Engine,
    headers: &HeaderMap,
) -> Result<Catalog, acloud_base::Error> {
    let own = cloud.instance.read().await?.language;
    let absences = match runtime.flight().await {
        Ok(flight) => flight.absences().await,
        Err(_) => Default::default(),
    };
    let seen = Seen {
        language: language::preferred(headers, &own),
        absences,
    };
    Catalog::load(&mut *cloud.connection().await?, seen).await
}
