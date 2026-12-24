mod access;
mod blobs;
mod calls;
mod chat;
mod collections;
mod convert;
mod directory;
mod files;
mod http;
mod live;
mod mail;
mod notifications;
mod outward;
mod pictures;
mod reading;
mod search;
mod secrets;
mod servers;
mod session;
mod shown;
mod sql;
#[cfg(feature = "testing")]
pub mod testing;
mod wanted;
mod webhooks;
mod work;

use std::sync::Arc;

use acloud_core::capabilities::{
    Capabilities, CapabilityError, Invocation as CoreInvocation, Principal, sql::SqlHost,
};
use acloud_runtime::{
    Fault, FaultKind, Identity, Invocation, PlatformInterface, PlatformProvider, PlatformSession,
    WitError,
};
use async_trait::async_trait;

pub use http::{Lookup, Outbound};
pub use outward::{Outward, Surroundings};
pub use pictures::{Picture, PictureError, Pictures, sniffed};
pub use rustls::ClientConfig;
pub use search::entry_page;

pub const WIT: [(&str, &str); 25] = [
    ("types", include_str!("../wit/types.wit")),
    ("chat", include_str!("../wit/chat.wit")),
    ("calls", include_str!("../wit/calls.wit")),
    ("webhooks", include_str!("../wit/webhooks.wit")),
    ("transactions", include_str!("../wit/transactions.wit")),
    ("identity", include_str!("../wit/identity.wit")),
    ("authorization", include_str!("../wit/authorization.wit")),
    ("sql", include_str!("../wit/sql.wit")),
    ("config", include_str!("../wit/config.wit")),
    ("log", include_str!("../wit/log.wit")),
    ("events", include_str!("../wit/events.wit")),
    ("jobs", include_str!("../wit/jobs.wit")),
    ("notifications", include_str!("../wit/notifications.wit")),
    ("directory", include_str!("../wit/directory.wit")),
    ("search", include_str!("../wit/search.wit")),
    ("live", include_str!("../wit/live.wit")),
    ("blobs", include_str!("../wit/blobs.wit")),
    ("mail", include_str!("../wit/mail.wit")),
    (
        "mail-submission",
        include_str!("../wit/mail-submission.wit"),
    ),
    ("mail-delivery", include_str!("../wit/mail-delivery.wit")),
    ("secrets", include_str!("../wit/secrets.wit")),
    ("servers", include_str!("../wit/servers.wit")),
    ("files", include_str!("../wit/files.wit")),
    ("http-client", include_str!("../wit/http-client.wit")),
    ("collections", include_str!("../wit/collections.wit")),
];

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error(transparent)]
    Wit(#[from] WitError),
    #[error("the client for outbound requests cannot be built")]
    Client(#[from] reqwest::Error),
}

pub struct Platform {
    capabilities: Capabilities,
    sql: SqlHost,
    interfaces: Vec<PlatformInterface>,
    gateway: Arc<http::Gateway>,
}

impl Platform {
    pub fn new(capabilities: Capabilities, sql: SqlHost) -> Result<Arc<Self>, PlatformError> {
        Self::with_outbound(capabilities, sql, Outbound::default())
    }

    pub fn with_outbound(
        capabilities: Capabilities,
        sql: SqlHost,
        outbound: Outbound,
    ) -> Result<Arc<Self>, PlatformError> {
        Ok(Arc::new(Self {
            capabilities,
            sql,
            interfaces: PlatformInterface::parse_package(&WIT)?,
            gateway: Arc::new(http::Gateway::new(outbound)?),
        }))
    }
}

fn fault(error: CapabilityError) -> Fault {
    match error {
        CapabilityError::Denied => Fault::new(FaultKind::Denied, ""),
        CapabilityError::NotFound => Fault::new(FaultKind::NotFound, ""),
        CapabilityError::Invalid(message) => Fault::new(FaultKind::Invalid, message),
        CapabilityError::Conflict(message) => Fault::new(FaultKind::Conflict, message),
        CapabilityError::Limit(message) => Fault::new(FaultKind::Limit, message),
        CapabilityError::Unavailable => Fault::new(FaultKind::Unavailable, ""),
    }
}

fn unavailable() -> Fault {
    Fault::new(FaultKind::Unavailable, "")
}

fn core_invocation(invocation: &Invocation) -> Result<CoreInvocation, Fault> {
    let principal = match &invocation.caller.identity {
        Identity::User(id) => Principal::User(id.parse().map_err(|_| unavailable())?),
        Identity::Service(name) => Principal::Service(name.to_string()),
    };
    Ok(CoreInvocation {
        scope: invocation.caller.scope.as_str().to_owned(),
        generation: invocation.generation.number().ok_or_else(unavailable)?,
        tenant: invocation.caller.tenant.as_str().to_owned(),
        plugin: invocation.plugin.as_str().to_owned(),
        digest: invocation.digest.as_str().to_owned(),
        principal,
    })
}

#[async_trait]
impl PlatformProvider for Platform {
    fn interfaces(&self) -> &[PlatformInterface] {
        &self.interfaces
    }

    async fn authorize(&self, invocation: &Invocation, interface: &str) -> Result<(), Fault> {
        self.capabilities
            .require_grant(&core_invocation(invocation)?, interface)
            .await
            .map_err(fault)
    }

    fn session(&self, invocation: &Invocation) -> Box<dyn PlatformSession> {
        Box::new(session::Session::new(
            self.capabilities.clone(),
            &self.sql,
            core_invocation(invocation),
            (invocation.files.clone(), invocation.caller.read_only),
            self.gateway.clone(),
        ))
    }
}
