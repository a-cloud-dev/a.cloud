use acloud_catalog::read_due_sources;
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_plugins::RegistryClient;
use laravel::prelude::*;

use crate::services::catalog::at;

pub async fn app_store(
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
) -> laravel::Result<()> {
    let by = By::System("app-store");
    match read_due_sources(&at(&cloud, &client), &by).await {
        Ok(failed) => {
            for (source, error) in failed {
                tracing::warn!(%source, %error, "a source of apps could not be read");
            }
        }
        Err(error) => tracing::warn!(%error, "the sources of apps could not be looked up"),
    }
    Ok(())
}
