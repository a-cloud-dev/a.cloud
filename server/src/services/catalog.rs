use std::sync::LazyLock;

use acloud_catalog::{At, Catalog, Examined, HostSide, Intact, Order, OrderedCode, Seen};
use acloud_core::Cloud;
use acloud_core::iam::Operator;
use acloud_plugins::RegistryClient;
use axum::http::HeaderMap;

use super::component_runtime::{AppInstall, Code, ComponentRuntime};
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
        host: &HOST,
        kept_ports: kept_ports(),
    }
}

pub(crate) async fn load_for(
    cloud: &Cloud,
    runtime: &ComponentRuntime,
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

pub(crate) fn installation(order: Order, operator: Operator, turn_on: bool) -> AppInstall {
    AppInstall {
        plugin: order.plugin,
        version: order.version,
        digest: order.digest,
        authority: order.authority,
        manifest: order.manifest,
        imports: order.imports,
        exports: order.exports,
        registry_id: order.source,
        operator,
        capabilities: order
            .permissions
            .into_iter()
            .map(|wanted| (wanted.capability, wanted.resource))
            .collect(),
        connections: order.connections,
        artwork: order.artwork,
        page: order.page,
        page_files: order.page_files,
        subscriptions: order.subscriptions,
        expected_revision: order.revision,
        turn_on,
        migrations: order.migrations,
        code: match order.code {
            OrderedCode::Stored(hash) => Code::Stored(hash),
            OrderedCode::New(bytes) => Code::New(bytes),
        },
    }
}
