use acloud_core::Cloud;
use acloud_core::servers::Line;
use acloud_platform::WorkQueue;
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
            connections: connections(cloud),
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

pub async fn take_over(cloud: Inject<Cloud>) -> laravel::Result<()> {
    let gone = cloud.servers.gone().await?;
    if !gone.is_empty() {
        give_back(&cloud, &gone).await?;
        acloud_mail::release(&mut *cloud.base.connection().await?, &gone).await?;
        cloud.servers.forget(&gone).await?;
        tracing::warn!(
            servers = gone.len(),
            "took over the work of servers that are gone"
        );
    }
    Ok(())
}

async fn give_back(cloud: &Cloud, gone: &[String]) -> laravel::Result<()> {
    WorkQueue::new(cloud.db.clone()).release(gone).await?;
    let mut c = cloud.base.connection().await?;
    acloud_search::release(&mut c, gone).await?;
    Ok(())
}

pub(crate) async fn leave(cloud: &Cloud) {
    let own = [cloud.servers.name()];
    let left = match give_back(cloud, &own).await {
        Ok(()) => cloud.servers.leave().await.map_err(Into::into),
        Err(error) => Err(error),
    };
    if let Err(error) = left {
        tracing::warn!(%error, "the other servers learn only in a while that this one is gone");
    }
}
