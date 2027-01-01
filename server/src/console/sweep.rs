use acloud_apps::remove_outdated;
use acloud_base::secret::unix_now;
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::jobs::Job;
use acloud_core::servers::Work;
use acloud_files::locks;
use acloud_rights::resources::sweep_kept;
use laravel::prelude::Inject;

use crate::services::page_files;

use super::unreachable::{Failed, purge_unreachable};

const AGENT_CALL_DAYS: i64 = 90;
const SECONDS_PER_DAY: i64 = 86_400;

pub async fn sweep(cloud: Inject<Cloud>) -> laravel::Result<()> {
    page_files::share_or_warn(&cloud.page_files).await;
    if !cloud.servers.duty().does(Work::Storage) {
        return Ok(());
    }
    let swept = cloud
        .jobs
        .exclusive(Job::StorageSweep, false, async || {
            Ok(sweep_storage(&cloud).await)
        })
        .await?;
    let mut failed = swept.unwrap_or_default();
    prune_records(&cloud, &mut failed).await;
    if failed.0.is_empty() {
        return Ok(());
    }
    Err(laravel::Error::msg(format!(
        "cleanup failed: {}",
        failed.0.join(", ")
    )))
}

async fn sweep_storage(cloud: &Cloud) -> Failed {
    let mut failed = Failed::default();
    let by = By::System("sweep-storage");
    let versions = failed.check(
        "old versions of apps",
        remove_outdated(&cloud.base, &by).await,
    );
    let blobs = failed.check("stored files", cloud.blobs.sweep().await);
    let uploads = failed.check("uploads", cloud.uploads.sweep().await);
    let locks = failed.check("locks", sweep_locks(cloud).await);
    let page_files = failed.check("page files", cloud.page_files.forget_unused().await);
    tracing::info!(versions, blobs, uploads, locks, page_files, "storage swept");
    purge_unreachable(cloud, &mut failed).await;
    failed
}

async fn sweep_locks(cloud: &Cloud) -> acloud_base::Result<u64> {
    let mut tx = cloud.base.begin();
    let locks = locks::sweep(&mut tx).await?;
    tx.commit().await?;
    Ok(locks)
}

async fn sweep_rights(cloud: &Cloud) -> acloud_base::Result<u64> {
    let mut tx = cloud.base.begin();
    let swept = sweep_kept(tx.conn().await?).await?;
    tx.commit().await?;
    Ok(swept)
}

async fn prune_records(cloud: &Cloud, failed: &mut Failed) {
    let sessions = &cloud.identity.sessions;
    let purged = failed.check(
        "audit log",
        acloud_base::audit::purge_expired(&cloud.base).await,
    );
    let idle = failed.check("idle sessions", sessions.prune_idle().await);
    let ended = failed.check("ended sessions", sessions.prune_ended().await);
    let places = failed.check(
        "places of sign-ins",
        cloud.identity.guesses.prune_places().await,
    );
    let rights = failed.check("rights never applied", sweep_rights(cloud).await);
    let questions = failed.check(
        "questions of the assistant",
        cloud.confirmations.forget_expired().await,
    );
    let installations = failed.check(
        "finished installations",
        cloud.installations.forget_finished().await,
    );
    let cutoff = unix_now() - AGENT_CALL_DAYS * SECONDS_PER_DAY;
    let calls = failed.check("agent calls", cloud.agents.prune_calls(cutoff).await);
    tracing::info!(
        purged,
        idle,
        ended,
        places,
        rights,
        questions,
        installations,
        calls,
        "records pruned"
    );
}
