use std::net::IpAddr;

use super::{TrustContext, ZoneSnapshot, resolve_trust};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    pub fixed_zone: Option<String>,
    pub proxy_header: Option<String>,
    pub address: Option<IpAddr>,
}

impl Origin {
    #[must_use]
    pub fn trust(&self, zones: &ZoneSnapshot) -> TrustContext {
        resolve_trust(
            zones,
            self.fixed_zone.as_deref(),
            self.proxy_header.as_deref(),
            self.address,
        )
    }
}
