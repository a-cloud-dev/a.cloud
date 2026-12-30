use acloud_apps::remove_outdated;
use acloud_base::secret::unix_now;
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::jobs::Job;
use acloud_files::locks;
use laravel::prelude::Inject;

use super::unreachable::purge_unreachable;

const AGENT_CALL_DAYS: i64 = 90;
const SECONDS_PER_DAY: i64 = 86_400;

pub async fn sweep(cloud: Inject<Cloud>) -> laravel::Result<()> {
    let swept = cloud
        .jobs
        .exclusive(Job::StorageSweep, false, async || {
            let versions = remove_outdated(&cloud.base, &By::System("sweep-storage")).await?;
            let blobs = cloud.blobs.sweep().await?;
            let uploads = cloud.uploads.sweep().await?;
            let mut tx = cloud.base.begin();
            let locks = locks::sweep(&mut tx).await?;
            tx.commit().await?;
            let failed = purge_unreachable(&cloud).await;
            Ok((versions, blobs, uploads, locks, failed))
        })
        .await?;
    let mut failed = Vec::new();
    if let Some((versions, blobs, uploads, locks, unpurged)) = swept {
        tracing::info!(versions, blobs, uploads, locks, "storage swept");
        failed = unpurged;
    }
    prune_records(&cloud).await?;
    if failed.is_empty() {
        return Ok(());
    }
    Err(laravel::Error::msg(format!(
        "cleanup failed: {}",
        failed.join(", ")
    )))
}

async fn prune_records(cloud: &Cloud) -> acloud_base::Result<()> {
    let purged = acloud_base::audit::purge_expired(&cloud.base).await?;
    let idle = cloud.identity.sessions.prune_idle().await?;
    let ended = cloud.identity.sessions.prune_ended().await?;
    let places = cloud.identity.guesses.prune_places().await?;
    tracing::info!(purged, idle, ended, places, "identity records pruned");
    prune_agent_calls(cloud).await
}

async fn prune_agent_calls(cloud: &Cloud) -> acloud_base::Result<()> {
    let cutoff = unix_now() - AGENT_CALL_DAYS * SECONDS_PER_DAY;
    let calls = cloud.agents.prune_calls(cutoff).await?;
    tracing::info!(calls, "old agent calls pruned");
    Ok(())
}
