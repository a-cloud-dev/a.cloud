use std::fmt::Display;

use acloud_base::secret::unix_now;
use acloud_core::Cloud;
use acloud_files::shares::sweep_all;
use acloud_platform::{LiveFeeds, clear_farewells};

use crate::support::retention;

const SENT_MESSAGE_DAYS: i64 = 30;
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Default)]
pub(super) struct Failed(pub(super) Vec<&'static str>);

impl Failed {
    pub(super) fn check<T: Default>(
        &mut self,
        step: &'static str,
        result: Result<T, impl Display>,
    ) -> T {
        result.unwrap_or_else(|error| {
            tracing::error!(step, %error, "a cleanup step failed");
            self.0.push(step);
            T::default()
        })
    }
}

pub(super) async fn purge_unreachable(cloud: &Cloud, failed: &mut Failed) {
    let shares = failed.check("expired shares", sweep_all(&cloud.base).await);
    let finished = unix_now() - SENT_MESSAGE_DAYS * SECONDS_PER_DAY;
    let sent = failed.check("sent messages", forget_messages(cloud, finished).await);
    let extracts = failed.check("text extracts", cloud.search.sweep().await);
    let rooms = LiveFeeds::new(cloud).rooms;
    let steps = failed.check(
        "steps of shared editing",
        rooms.forget_outlived(unix_now()).await,
    );
    let accounts = failed.check("deleted accounts", erase_accounts(cloud).await);
    let left = failed.check(
        "things of people who are gone",
        clear_farewells(&cloud.base).await,
    );
    tracing::info!(
        shares,
        sent,
        extracts,
        steps,
        accounts,
        left,
        "unreachable data purged"
    );
}

async fn forget_messages(cloud: &Cloud, before: i64) -> acloud_base::Result<u64> {
    acloud_mail::forget_finished(&mut *cloud.connection().await?, before).await
}

async fn erase_accounts(cloud: &Cloud) -> acloud_base::Result<u64> {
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
