use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::servers::Work;
use laravel::prelude::Inject;

const AT_A_TIME: Duration = Duration::from_secs(5);

pub async fn leaving(cloud: Inject<Cloud>) -> laravel::Result<()> {
    if !cloud.servers.duty().does(Work::Storage) {
        return Ok(());
    }
    let gone = cloud.users.steps().work(AT_A_TIME).await?;
    if gone > 0 {
        tracing::info!(gone, "accounts and team folders deleted for good");
    }
    Ok(())
}
