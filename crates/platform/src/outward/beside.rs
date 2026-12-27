use std::net::IpAddr;
use std::sync::Arc;

use acloud_base::net::innermost;
use acloud_rights::zones::ZoneSnapshot;
use async_trait::async_trait;

use super::surroundings::Near;

pub(super) struct Beside {
    pub near: Option<Arc<Near>>,
    pub zones: ZoneSnapshot,
}

pub(super) fn is_beside(near: Option<&Near>, zones: &ZoneSnapshot, address: IpAddr) -> bool {
    let is_near = |near: &Near| near.holds(address) || near.holds(innermost(address));
    zones.is_refused(address) || near.is_some_and(is_near)
}

#[async_trait]
impl acloud_outbound::Border for Beside {
    async fn refuses(&self, found: &[IpAddr]) -> Result<bool, String> {
        let mut found = found.iter();
        Ok(found.any(|address| is_beside(self.near.as_deref(), &self.zones, *address)))
    }
}
