use laravel::prelude::*;

use crate::services::Relay;

pub async fn outgoing_messages(relay: Inject<Relay>) -> laravel::Result<()> {
    if let Err(error) = relay.send_due().await {
        tracing::warn!(%error, "waiting messages could not be sent");
    }
    Ok(())
}
