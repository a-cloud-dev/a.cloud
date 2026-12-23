mod access;
mod blobs;
mod calls;
mod chat;
mod convert;
mod directory;
mod live;
mod mail;
mod notifications;
mod search;
mod session;
mod sql;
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

pub use search::entry_page;

pub const WIT: [(&str, &str); 19] = [
    ("types", include_str!("../wit/types.wit")),
    ("chat", include_str!("../wit/chat.wit")),
    ("calls", include_str!("../wit/calls.wit")),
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
];

pub struct Platform {
    capabilities: Capabilities,
    sql: SqlHost,
    interfaces: Vec<PlatformInterface>,
}

impl Platform {
    pub fn new(capabilities: Capabilities, sql: SqlHost) -> Result<Arc<Self>, WitError> {
        let interfaces = PlatformInterface::parse_package(&WIT)?;
        Ok(Arc::new(Self {
            capabilities,
            sql,
            interfaces,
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
            invocation.files.clone(),
        ))
    }
}
