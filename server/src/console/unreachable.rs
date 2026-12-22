use acloud_core::Cloud;
use acloud_core::secret::unix_now;

use crate::support::retention;

const FINISHED_MAIL_DAYS: i64 = 7;
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Default)]
struct Failed(Vec<&'static str>);

impl Failed {
    fn check(&mut self, step: &'static str, result: acloud_core::Result<u64>) -> u64 {
        result.unwrap_or_else(|error| {
            tracing::error!(step, %error, "a cleanup step failed");
            self.0.push(step);
            0
        })
    }
}

pub async fn purge_unreachable(cloud: &Cloud) -> Vec<&'static str> {
    let mut failed = Failed::default();
    let shares = failed.check("expired shares", cloud.shares.sweep_expired().await);
    let finished = unix_now() - FINISHED_MAIL_DAYS * SECONDS_PER_DAY;
    let queued = failed.check("mail queue", cloud.mail.purge_finished(finished).await);
    let messages = failed.check("orphaned mail", cloud.mail.purge_orphans().await);
    let extracts = failed.check("text extracts", cloud.search.sweep_extract_cache().await);
    let edits = failed.check("edit operations", cloud.editing.sweep().await);
    let accounts = failed.check("deleted accounts", erase_accounts(cloud).await);
    tracing::info!(
        shares,
        queued,
        messages,
        extracts,
        edits,
        accounts,
        "unreachable data purged"
    );
    failed.0
}

async fn erase_accounts(cloud: &Cloud) -> acloud_core::Result<u64> {
    let days = retention::deleted_account_days(cloud).await?;
    let mut purged = cloud.users.purge_expired(days).await?;
    for (id, error) in &purged.failed {
        tracing::error!(id, %error, "a deleted account could not be erased");
    }
    if purged.failed.is_empty() {
        return Ok(purged.erased);
    }
    tracing::info!(erased = purged.erased, "other deleted accounts were erased");
    Err(purged.failed.swap_remove(0).1)
}
