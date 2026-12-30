use acloud_core::Cloud;
use acloud_core::servers::Line;
use laravel::Application;
use laravel::prelude::Inject;

use crate::config::ClusterConfig;
use crate::services::{connections, store_of};

pub(super) async fn join(app: &Application, cloud: &Cloud) -> laravel::Result<()> {
    let config = app.config();
    let together = cloud
        .servers
        .join(Line {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            zone: config.section::<ClusterConfig>().effective_zone(),
            store: store_of(config)?,
            connections: connections(config),
        })
        .await?;
    tracing::info!(
        servers = together.servers,
        connections = together.connections,
        accepted = together.accepted,
        "joined the servers of this cloud"
    );
    Ok(())
}

pub async fn stay(cloud: Inject<Cloud>) -> laravel::Result<()> {
    cloud.servers.stay().await?;
    Ok(())
}

pub(super) async fn leave(cloud: &Cloud) {
    if let Err(error) = cloud.servers.leave().await {
        tracing::warn!(%error, "the other servers learn only in a while that this one is gone");
    }
}
