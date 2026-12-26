mod allowance;
mod audit;
mod authorization;
mod blobs;
mod channel;
mod directory;
mod drive;
mod finding;
mod grant;
mod hooks;
mod hosts;
mod identity;
mod indexing;
mod key_admin;
mod live;
mod log;
mod news;
mod notices;
mod outgoing;
mod own_keys;
mod peers;
mod pending;
mod purge;
mod recent;
mod reservations;
mod secret_admin;
mod secrets;
mod server_admin;
mod servers;
mod settings;
mod signing;
#[cfg(feature = "testing")]
pub(crate) use purge::APP_DATA;
pub use purge::purge_app;
mod staged;
mod transaction;
mod uploads;
mod work;

pub use authorization::{
    Accessible, AccessiblePage, Grantee, HeldRoom, HeldStream, MAX_PAGE, MAX_PEOPLE, Member,
    PeopleAsked, PeoplePage, PersonActions, Resource, ResourceShare, RoomGuard, RoomRight,
    RoomRights, RoomStanding, StreamStanding, Watcher,
};
pub use blobs::{CallBlobs, PluginBlob};
pub use channel::{
    Appended, Backlog, LIVE_ROOMS, LiveDocument, LiveMember, LiveOp, LiveRooms, MAX_BATCH_BYTES,
    MAX_BATCH_OPS, MAX_PRESENCE_BYTES, MAX_SIGNAL_BYTES, MAX_SNAPSHOT_BYTES, Membership, Room,
    RoomEvent, RoomNotice,
};
pub use directory::{Party, PartyRef};
pub use drive::{
    DefaultFor, FileGrant, FilePage, FolderGrant, GivenFile, Giving, Keep, LiveOpener, OpenDefault,
    PluginEntry,
};
pub use finding::FoundEntry;
pub use grant::FREE_INTERFACES;
pub use hooks::{Hook, HookRefusal, OpenedHook, Report};
pub use identity::{Actor, ActorKind, Person};
pub use indexing::SearchEntry;
pub(crate) use indexing::{readable_entries, visible_entries};
pub use key_admin::MadeKey;
pub use live::{Following, LiveChange, LiveSubject, PluginChanges, now_millis};
pub use log::{Level, LogLine};
pub use news::{HeardNews, NewsFeed, PluginNews};
pub use notices::Notice;
pub use outgoing::{
    MailAddressee, MailAttachment, MailDraft, MailIdentity, SendRequest, Submitted,
};
pub use secret_admin::NewSecret;
pub use secrets::Secret;
pub use servers::ApprovedServer;
pub use settings::{MAX_SETTING_TEXT, SettingChange, SettingValue, declared_settings};
pub use staged::{BlobUpload, MAX_UPLOAD_BYTES};
pub use transaction::PlatformTransaction;
pub use uploads::{PluginFile, Uploader};
pub use work::{Claim, Delivery, NewJob, Work, WorkRest};

use sqlx::PgPool;

use acloud_base::rights::Proof;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CapabilityError {
    #[error("denied")]
    Denied,
    #[error("not found")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Limit(String),
    #[error("unavailable")]
    Unavailable,
}

pub type CapabilityResult<T> = Result<T, CapabilityError>;

impl From<sqlx::Error> for CapabilityError {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(%error, "a platform capability failed in the database");
        Self::Unavailable
    }
}

impl From<acloud_store::Error> for CapabilityError {
    fn from(error: acloud_store::Error) -> Self {
        use acloud_store::Error;
        match error {
            Error::Denied => Self::Denied,
            Error::NotFound => Self::NotFound,
            Error::Invalid(reason) => Self::Invalid(reason),
            Error::Conflict(reason) => Self::Conflict(reason),
            Error::Limit(reason) => Self::Limit(reason),
            Error::Unavailable => Self::Unavailable,
            Error::Base(error) => error.into(),
        }
    }
}

impl From<crate::Error> for CapabilityError {
    fn from(error: crate::Error) -> Self {
        use crate::Error;
        match error {
            Error::NotFound => Self::NotFound,
            Error::Forbidden | Error::Unauthorized => Self::Denied,
            Error::Changed => Self::Conflict("changed".into()),
            Error::AlreadyExists(name) => Self::Conflict(format!("{name} already exists")),
            Error::Invalid { field, reason } => Self::Invalid(format!("{field}: {reason}")),
            Error::QuotaExceeded => Self::Limit("the quota is used up".into()),
            error @ (Error::Locked | Error::ParentMissing) => Self::Conflict(error.to_string()),
            error @ (Error::TeamFolderFull(_) | Error::Throttled) => Self::Limit(error.to_string()),
            other => {
                tracing::error!(error = %other, "a platform capability failed in the core");
                Self::Unavailable
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Principal {
    User(i64),
    Service(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub scope: String,
    pub generation: i64,
    pub tenant: String,
    pub plugin: String,
    pub digest: String,
    pub principal: Principal,
}

#[derive(Clone)]
pub struct Capabilities {
    allowance: allowance::Allowance,
    db: PgPool,
    reservations: reservations::Reservations,
    declarations: settings::Declarations,
    blobs: Option<acloud_files::blobs::Blobs>,
    vault: Option<std::sync::Arc<dyn acloud_store::SecretVault>>,
    files: Option<crate::files::Files>,
    painter: Option<std::sync::Arc<dyn crate::files::PreviewPainter>>,
    public_url: std::sync::Arc<str>,
    proof: Proof,
}

impl Capabilities {
    pub fn new(db: PgPool) -> Self {
        Self {
            db,
            allowance: allowance::Allowance::default(),
            reservations: reservations::Reservations::default(),
            declarations: settings::Declarations::default(),
            blobs: None,
            vault: None,
            files: None,
            painter: None,
            public_url: "".into(),
            proof: Proof::default(),
        }
    }

    pub fn with_proof(self, proof: Proof) -> Self {
        Self { proof, ..self }
    }

    pub const fn proof(&self) -> &Proof {
        &self.proof
    }

    pub fn with_public_url(self, url: &str) -> Self {
        Self {
            public_url: url.trim_end_matches('/').into(),
            ..self
        }
    }
}
