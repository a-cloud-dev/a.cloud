use acloud_core::Cloud;
use acloud_mail::Relay;
use laravel::prelude::*;

pub async fn outgoing_messages(cloud: Inject<Cloud>, relay: Inject<Relay>) -> laravel::Result<()> {
    if let Err(error) = relay.send_due(&cloud.servers.name()).await {
        tracing::warn!(%error, "waiting messages could not be sent");
    }
    Ok(())
}
