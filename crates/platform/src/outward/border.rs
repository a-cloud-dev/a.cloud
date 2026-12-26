use std::net::IpAddr;
use std::sync::Arc;

use acloud_rights::zones::Access;

use super::Outward;

#[derive(Clone)]
pub struct Border {
    outward: Arc<Outward>,
    access: Access,
}

impl Border {
    pub fn new(outward: Arc<Outward>, access: Access) -> Self {
        Self { outward, access }
    }

    pub async fn refuses(&self, found: &[IpAddr]) -> Result<bool, String> {
        let zones = self.access.snapshot().await;
        let zones = zones.map_err(|error| error.to_string())?;
        let refused = self.outward.refuses(found, &zones).await;
        refused.map_err(|failure| format!("{failure:?}"))
    }
}
