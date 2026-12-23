use acloud_core::Cloud;
use acloud_core::capabilities::Capabilities;
use acloud_core::secret::unix_now;
use laravel::prelude::Inject;

pub async fn collection_alarms(cloud: Inject<Cloud>) -> laravel::Result<()> {
    let raised = Capabilities::new(cloud.db.clone())
        .raise_alarms(unix_now())
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    if raised > 0 {
        tracing::info!(raised, "calendar alarms raised");
    }
    Ok(())
}
