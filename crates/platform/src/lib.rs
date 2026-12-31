mod access;
mod allowance;
mod blobs;
mod capability;
pub mod config;
mod convert;
mod directory;
mod events;
mod farewells;
mod files;
mod host;
mod http;
mod identity;
mod jobs;
mod live;
mod log;
mod mail_submission;
mod notifications;
mod outward;
mod package_files;
mod peers;
mod profiles;
mod purge;
mod reading;
mod search;
pub mod secrets;
pub mod servers;
mod session;
mod sql;
#[cfg(feature = "testing")]
pub mod testing;
mod transactions;
mod webhooks;
mod work;

use std::sync::Arc;

use acloud_rights::is_known_capability;
use acloud_rights::{Call as CoreInvocation, Error as CapabilityError, FREE_INTERFACES, Principal};
use acloud_runtime::{
    Fault, FaultKind, HostInterfaces, Identity, Invocation, PlatformInterface, PlatformProvider,
    PlatformSession, WitError,
};
use acloud_store::Stores;
use async_trait::async_trait;

pub use http::Outbound;
pub use outward::{Border, Outward, Surroundings};
pub use rustls::ClientConfig;
pub use search::entry_page;

pub use blobs::{
    AppBlobs, BlobUpload, CallBlobs, MAX_UPLOAD_BYTES, PluginBlob, PluginFile, Uploader, Uploads,
};
pub use config::{Settings, declared_settings, write_on as configure_on};
pub use directory::{Directory, Party, PartyRef, Position};
pub use farewells::clear_farewells;
pub use files::{
    Asking, ChangePage, DefaultFor, Drive, FileAccess, FileGifts, FileGrant, FileOpeners, FilePage,
    FolderGrant, GivenFile, GivenReading, Giving, Keep, OpenDefault, PluginEntry, PreviewPainter,
    Reader, Reading, ReadingState, ReadingSwitch, Whose, begin_key, drop_readings,
};
pub use host::{Host, Outside};
pub use live::{
    Appended, Backlog, Following, HeardNews, LIVE_ROOMS, LiveChange, LiveDocument, LiveDocuments,
    LiveFeeds, LiveMember, LiveOp, LiveRooms, MAX_BATCH_BYTES, MAX_BATCH_OPS, MAX_PRESENCE_BYTES,
    MAX_SIGNAL_BYTES, MAX_SNAPSHOT_BYTES, Membership, NewsFeed, PluginChanges, PluginNews, Room,
    RoomEvent, RoomNotice, now_millis,
};
pub use log::{Level, LogLine};
pub use mail_submission::{OutgoingMail, fail_overdue_mail};
pub use notifications::{Notice, Notices};
pub use purge::purge_app;
pub use search::finding::{Finding, FoundEntry};
pub use search::indexing::{SearchEntry, SearchIndex};
pub use search::newest::FoundPage;
pub use search::sifting::Sifted;
pub use secrets::{MadeKey, NewSecret, OwnKeys, Secret, Secrets};
pub use servers::{ApprovedServer, Servers};
pub use transactions::PlatformTransaction;
pub use webhooks::{Hook, HookRefusal, MAX_REPORT_BYTES, OpenedHook, Report, Webhooks};
pub use work::{Claim, Delivery, Fetches, NewJob, Work, WorkQueue, WorkRest};

pub const WIT: [(&str, &str); 24] = [
    ("types", include_str!("../wit/types.wit")),
    (
        "webhooks",
        <webhooks::wire::Webhooks as capability::Capability>::ABOUT.wit,
    ),
    (
        "transactions",
        <transactions::wire::Transactions as capability::Capability>::ABOUT.wit,
    ),
    (
        "identity",
        <identity::Identity as capability::Capability>::ABOUT.wit,
    ),
    ("authorization", include_str!("../wit/authorization.wit")),
    (
        "farewells",
        <farewells::wire::Farewells as capability::Capability>::ABOUT.wit,
    ),
    ("sql", <sql::Sql as capability::Capability>::ABOUT.wit),
    (
        "config",
        <config::wire::Config as capability::Capability>::ABOUT.wit,
    ),
    ("log", <log::wire::Log as capability::Capability>::ABOUT.wit),
    (
        "peers",
        <peers::wire::Peers as capability::Capability>::ABOUT.wit,
    ),
    (
        "events",
        <events::Events as capability::Capability>::ABOUT.wit,
    ),
    ("jobs", <jobs::Jobs as capability::Capability>::ABOUT.wit),
    (
        "notifications",
        <notifications::wire::Notifications as capability::Capability>::ABOUT.wit,
    ),
    (
        "directory",
        <directory::wire::Directory as capability::Capability>::ABOUT.wit,
    ),
    (
        "profiles",
        <profiles::Profiles as capability::Capability>::ABOUT.wit,
    ),
    (
        "search",
        <search::wire::Search as capability::Capability>::ABOUT.wit,
    ),
    (
        "live",
        <live::wire::Live as capability::Capability>::ABOUT.wit,
    ),
    (
        "blobs",
        <blobs::wire::Blobs as capability::Capability>::ABOUT.wit,
    ),
    (
        "package-files",
        <package_files::PackageFiles as capability::Capability>::ABOUT.wit,
    ),
    (
        "mail-submission",
        <mail_submission::wire::Mail as capability::Capability>::ABOUT.wit,
    ),
    (
        "secrets",
        <secrets::wire::Secrets as capability::Capability>::ABOUT.wit,
    ),
    (
        "servers",
        <servers::wire::Servers as capability::Capability>::ABOUT.wit,
    ),
    ("files", include_str!("../wit/files.wit")),
    (
        "http-client",
        <http::Gateway as capability::Capability>::ABOUT.wit,
    ),
];

pub fn host_interfaces() -> HostInterfaces {
    let names = WIT.iter();
    names
        .map(|(name, _)| format!("acloud:platform/{name}@1.0.0"))
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error(transparent)]
    Wit(#[from] WitError),
    #[error("the client for outbound requests cannot be built")]
    Client(#[from] reqwest::Error),
}

pub struct Platform {
    capabilities: Host,
    sql: Stores,
    interfaces: Vec<PlatformInterface>,
    routes: capability::Routes,
}

impl Platform {
    pub fn new(
        capabilities: Host,
        sql: Stores,
        border: Border,
    ) -> Result<Arc<Self>, PlatformError> {
        let outbound = Outbound {
            border: Some(border),
            ..Outbound::default()
        };
        Self::with_outbound(capabilities, sql, outbound)
    }

    pub fn with_outbound(
        capabilities: Host,
        sql: Stores,
        outbound: Outbound,
    ) -> Result<Arc<Self>, PlatformError> {
        let routes: capability::Routes = Arc::new([
            Box::new(secrets::wire::Secrets {
                secrets: capabilities.secrets.clone(),
                keys: capabilities.keys.clone(),
            }),
            Box::new(events::Events),
            Box::new(jobs::Jobs),
            Box::new(notifications::wire::Notifications),
            Box::new(search::wire::Search),
            Box::new(sql::Sql),
            Box::new(transactions::wire::Transactions),
            Box::new(log::wire::Log),
            Box::new(peers::wire::Peers {
                host: capabilities.clone(),
            }),
            Box::new(identity::Identity {
                host: capabilities.clone(),
            }),
            Box::new(farewells::wire::Farewells {
                host: capabilities.clone(),
            }),
            Box::new(live::wire::Live {
                blobs: capabilities.blobs.clone(),
            }),
            Box::new(blobs::wire::Blobs {
                blobs: capabilities.blobs.clone(),
            }),
            Box::new(package_files::PackageFiles {
                blobs: capabilities.blobs.clone(),
            }),
            Box::new(mail_submission::wire::Mail {
                outgoing: capabilities.outgoing.clone(),
            }),
            Box::new(directory::wire::Directory {
                directory: capabilities.directory.clone(),
            }),
            Box::new(profiles::Profiles {
                db: capabilities.rights().db().clone(),
                iam: capabilities.iam.clone(),
            }),
            Box::new(config::wire::Config {
                settings: capabilities.settings.clone(),
                public_url: capabilities.webhooks.public_url.clone(),
            }),
            Box::new(webhooks::wire::Webhooks {
                webhooks: capabilities.webhooks.clone(),
            }),
            Box::new(servers::wire::Servers {
                servers: capabilities.servers.clone(),
            }),
            Box::new(http::Gateway::new(capabilities.clone(), outbound)?),
        ]);
        Ok(Arc::new(Self {
            interfaces: PlatformInterface::parse_package(&WIT)?,
            sql: sql.under(capabilities.proof().clone()),
            capabilities,
            routes,
        }))
    }
}

fn fault(error: CapabilityError) -> Fault {
    match error {
        CapabilityError::Denied => Fault::new(FaultKind::Denied, ""),
        CapabilityError::NotFound => Fault::new(FaultKind::NotFound, ""),
        CapabilityError::Invalid(message) => Fault::new(FaultKind::Invalid, message),
        CapabilityError::Conflict(message) => Fault::new(FaultKind::Conflict, message),
        CapabilityError::Refused(refused) => Fault::new(FaultKind::Conflict, refused.sentence),
        CapabilityError::Limit(message) => Fault::new(FaultKind::Limit, message),
        CapabilityError::Unavailable => Fault::new(FaultKind::Unavailable, ""),
    }
}

fn is_listed(interface: &str) -> bool {
    let capability = interface.split('@').next().unwrap_or(interface);
    FREE_INTERFACES.contains(&capability) || is_known_capability(capability)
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
        agent_key: invocation.caller.agent_key,
        is_unattended: invocation.caller.is_unattended,
    })
}

#[async_trait]
impl PlatformProvider for Platform {
    fn interfaces(&self) -> &[PlatformInterface] {
        &self.interfaces
    }

    async fn authorize(&self, invocation: &Invocation, interface: &str) -> Result<(), Fault> {
        if !is_listed(interface) {
            return Err(Fault::new(FaultKind::Denied, ""));
        }
        let by = core_invocation(invocation)?;
        let rights = self.capabilities.rights();
        rights.require(&by, interface).await.map_err(fault)
    }

    fn session(&self, invocation: &Invocation) -> Box<dyn PlatformSession> {
        Box::new(session::Session::new(
            self.capabilities.clone(),
            &self.sql,
            core_invocation(invocation),
            (
                invocation.files.clone(),
                &invocation.caller,
                &invocation.chain,
            ),
            self.routes.clone(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capability_the_core_does_not_list_is_refused() {
        assert!(!is_listed("acloud:platform/teleport@1.0.0"));
        for (name, _) in WIT {
            assert!(
                is_listed(&format!("acloud:platform/{name}@1.0.0")),
                "{name}"
            );
        }
    }
}
