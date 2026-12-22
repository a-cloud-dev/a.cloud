use acloud_core::Cloud;
use acloud_core::jobs::Job;
use acloud_core::secret::unix_now;
use laravel::prelude::Inject;

use super::unreachable::purge_unreachable;
use crate::services::Office;

const AGENT_CALL_DAYS: i64 = 90;
const WIKI_TRASH_DAYS: i64 = 30;
const SECONDS_PER_DAY: i64 = 86_400;

pub async fn sweep(cloud: Inject<Cloud>, office: Inject<Office>) -> laravel::Result<()> {
    let swept = cloud
        .jobs
        .exclusive(Job::StorageSweep, false, async || {
            let blobs = cloud.files.sweep_blobs().await?;
            let uploads = cloud.uploads.sweep_stale().await?;
            let locks = cloud.locks.sweep().await?;
            let changes =
                cloud.collections.prune_changes().await? + cloud.calendars.prune_inbox().await?;
            let failed = purge_unreachable(&cloud).await;
            Ok((blobs, uploads, locks, changes, failed))
        })
        .await?;
    let mut failed = Vec::new();
    if let Some((blobs, uploads, locks, changes, unpurged)) = swept {
        tracing::info!(blobs, uploads, locks, changes, "storage swept");
        failed = unpurged;
    }
    let cached = office.sweep(cloud.files.blobs()).await;
    tracing::info!(cached, "office cache swept");
    prune_records(&cloud).await?;
    if failed.is_empty() {
        return Ok(());
    }
    Err(laravel::Error::msg(format!(
        "cleanup failed: {}",
        failed.join(", ")
    )))
}

async fn prune_records(cloud: &Cloud) -> acloud_core::Result<()> {
    let purged = cloud.identity.audit.purge_expired().await?;
    let idle = cloud.identity.sessions.prune_idle().await?;
    tracing::info!(purged, idle, "identity records pruned");
    prune_agent_calls(cloud).await?;
    prune_apps(cloud).await
}

async fn prune_apps(cloud: &Cloud) -> acloud_core::Result<()> {
    let trash = cloud.wiki.purge_expired_trash(WIKI_TRASH_DAYS).await?;
    tracing::info!(trash, "wiki trash purged");
    let admissions = cloud.calls.sweep_admissions().await?;
    tracing::info!(admissions, "old meeting requests pruned");
    Ok(())
}

async fn prune_agent_calls(cloud: &Cloud) -> acloud_core::Result<()> {
    let cutoff = unix_now() - AGENT_CALL_DAYS * SECONDS_PER_DAY;
    let calls = cloud.agents.prune_calls(cutoff).await?;
    tracing::info!(calls, "old agent calls pruned");
    Ok(())
}
