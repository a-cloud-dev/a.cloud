use super::{Capabilities, CapabilityResult};
use crate::events::NodeListener;
use crate::plugins::CHANNEL_RIGHTS;

pub struct RightsChanges(NodeListener);

impl RightsChanges {
    pub async fn next(&mut self) -> CapabilityResult<()> {
        self.0.try_recv().await?;
        Ok(())
    }
}

impl Capabilities {
    pub async fn rights_changes(&self) -> CapabilityResult<RightsChanges> {
        Ok(RightsChanges(
            NodeListener::connect(&self.db, &[CHANNEL_RIGHTS]).await?,
        ))
    }
}
