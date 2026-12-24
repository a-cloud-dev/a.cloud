use sqlx::postgres::PgListener;

use super::{Capabilities, CapabilityResult};

pub struct RightsChanges(PgListener);

impl RightsChanges {
    pub async fn next(&mut self) -> CapabilityResult<()> {
        self.0.try_recv().await?;
        Ok(())
    }
}

impl Capabilities {
    pub async fn rights_changes(&self) -> CapabilityResult<RightsChanges> {
        let mut listener = PgListener::connect_with(&self.db).await?;
        listener.listen("acloud_plugin_rights").await?;
        Ok(RightsChanges(listener))
    }
}
