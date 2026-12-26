use std::collections::BTreeMap;

use acloud_core::Cloud;
use acloud_core::identity::{NewAuditEvent, Outcome};
use laravel::console::{Console, clap, command};
use laravel::prelude::Inject;

#[derive(clap::Parser)]
#[command(
    name = "network:open",
    about = "Lift every restriction by network zone, when nobody can reach the administration"
)]
pub(super) struct OpenNetwork {}

async fn note(cloud: &Cloud) {
    let event = NewAuditEvent {
        actor_id: None,
        actor_name: "console".to_owned(),
        action: "admin.network.open".to_owned(),
        outcome: Outcome::Ok,
        object_type: "network".to_owned(),
        object_id: String::new(),
        object_label: String::new(),
        ip: String::new(),
        user_agent: String::new(),
        details: BTreeMap::new(),
    };
    if let Err(error) = cloud.identity.audit.record(event).await {
        tracing::error!(%error, "the network was opened, but the audit does not say so");
    }
}

#[command]
impl OpenNetwork {
    async fn handle(self, cloud: Inject<Cloud>, console: &mut Console) -> laravel::Result<u8> {
        match cloud.access.save_policies(&[]).await {
            Ok(()) => {
                note(&cloud).await;
                console.success("Every app can be opened from every network again.".to_owned());
                Ok(0)
            }
            Err(error) => {
                console.error(error.to_string());
                Ok(1)
            }
        }
    }
}
