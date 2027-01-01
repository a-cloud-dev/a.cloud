use acloud_apps::give_up_runs;
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::servers::{Duty, Line};
use acloud_platform::WorkQueue;
use laravel::Application;
use laravel::prelude::Inject;

use crate::config::ClusterConfig;
use crate::services::{connections, store_of};

const TAKING_OVER: &str = "take-over";

pub(super) async fn join(app: &Application, cloud: &Cloud) -> laravel::Result<()> {
    let config = app.config();
    let cluster = config.section::<ClusterConfig>();
    let together = cloud
        .servers
        .join(Line {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            zone: cluster.effective_zone(),
            store: store_of(config)?,
            connections: connections(cloud),
            pool: cluster.pool_name().to_owned(),
            work: cluster.work(),
        })
        .await?;
    tracing::info!(
        servers = together.servers,
        connections = together.connections,
        accepted = together.accepted,
        "joined the servers of this cloud"
    );
    say_what_a_pool_lacks(&cloud.servers.duty());
    Ok(())
}

fn say_what_a_pool_lacks(duty: &Duty) {
    let pool = &duty.pool;
    if duty.is_unknown() {
        tracing::warn!(
            pool,
            "ACLOUD_POOL names a pool that does not exist, so this server takes no jobs and \
             opens no ports of apps while another server does: make the pool, or correct the name"
        );
    } else if duty.is_empty_pool() {
        tracing::warn!(
            pool,
            "this pool has no apps, so this server takes no jobs and opens no ports of apps while \
             another server does"
        );
    }
}

pub async fn stay(cloud: Inject<Cloud>) -> laravel::Result<()> {
    let before = cloud.servers.duty();
    cloud.servers.stay().await?;
    let now = cloud.servers.duty();
    if before.own_apps() != now.own_apps() {
        say_what_a_pool_lacks(&now);
    }
    Ok(())
}

pub async fn take_over(cloud: Inject<Cloud>) -> laravel::Result<()> {
    let gone = cloud.servers.gone().await?;
    if !gone.is_empty() {
        give_back(&cloud, &gone).await?;
        acloud_mail::release(&mut *cloud.base.connection().await?, &gone).await?;
    }
    undo_half_done(&cloud, &gone).await?;
    if !gone.is_empty() {
        cloud.servers.forget(&gone).await?;
        tracing::warn!(
            servers = gone.len(),
            "took over the work of servers that are gone"
        );
    }
    Ok(())
}

async fn undo_half_done(cloud: &Cloud, gone: &[String]) -> laravel::Result<()> {
    let by = By::System(TAKING_OVER);
    let given_up = give_up_runs(&cloud.base, gone, &by)
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    for (attempt, error) in &given_up.failed {
        tracing::error!(attempt, %error, "a half done change of apps was not undone");
    }
    Ok(())
}

async fn give_back(cloud: &Cloud, gone: &[String]) -> laravel::Result<()> {
    WorkQueue::new(cloud.db.clone()).release(gone).await?;
    let mut c = cloud.base.connection().await?;
    acloud_search::release(&mut c, gone).await?;
    Ok(())
}

async fn hand_over(cloud: &Cloud, own: &[String]) -> laravel::Result<()> {
    give_back(cloud, own).await?;
    undo_half_done(cloud, own).await?;
    cloud.servers.leave().await?;
    Ok(())
}

pub(crate) async fn leave(cloud: &Cloud) {
    let own = [cloud.servers.name()];
    if let Err(error) = hand_over(cloud, &own).await {
        tracing::warn!(%error, "the other servers learn only in a while that this one is gone");
    }
}
