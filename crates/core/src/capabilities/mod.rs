mod allowance;
mod audit;
mod authorization;
mod blobs;
mod channel;
mod directory;
mod drive;
mod finding;
pub mod grant;
mod host;
pub mod identity;
mod indexing;
mod live;
mod log;
mod news;
mod notices;
mod outgoing;
pub mod peers;
mod pending;
mod purge;
mod recent;
pub mod secrets;
pub mod servers;
pub mod settings;
#[cfg(feature = "testing")]
pub(crate) use purge::APP_DATA;
pub use purge::purge_app;
mod transaction;
mod webhooks;
mod work;

pub use authorization::{
    Accessible, AccessiblePage, Grantee, HeldRoom, HeldStream, MAX_PAGE, MAX_PEOPLE, Member,
    PeopleAsked, PeoplePage, PersonActions, Resource, ResourceShare, Resources, RoomGuard,
    RoomRight, RoomRights, RoomStanding, StreamStanding, Watcher,
};
pub use blobs::{
    AppBlobs, BlobUpload, CallBlobs, MAX_UPLOAD_BYTES, PluginBlob, PluginFile, Uploader, Uploads,
};
pub use channel::{
    Appended, Backlog, LIVE_ROOMS, LiveDocument, LiveDocuments, LiveMember, LiveOp, LiveRooms,
    MAX_BATCH_BYTES, MAX_BATCH_OPS, MAX_PRESENCE_BYTES, MAX_SIGNAL_BYTES, MAX_SNAPSHOT_BYTES,
    Membership, Room, RoomEvent, RoomNotice,
};
pub use directory::{Directory, Party, PartyRef};
pub use drive::{
    DefaultFor, Drive, FileAccess, FileGifts, FileGrant, FileOpeners, FilePage, FolderGrant,
    GivenFile, Giving, Keep, LiveOpener, OpenDefault, PluginEntry, PreviewPainter,
};
pub use finding::FoundEntry;
pub use grant::FREE_INTERFACES;
pub use host::{Host, Outside};
pub use identity::{Actor, ActorKind, Person};
pub use indexing::{SearchEntry, SearchIndex};
pub(crate) use indexing::{readable_entries, visible_entries};
pub use live::{Following, LiveChange, LiveSubject, PluginChanges, now_millis};
pub use log::{Level, LogLine};
pub use news::{HeardNews, NewsFeed, PluginNews};
pub use notices::{Notice, Notices};
pub use outgoing::{
    MailAddressee, MailAttachment, MailDraft, MailIdentity, OutgoingMail, SendRequest, Submitted,
};
pub use secrets::{MadeKey, NewSecret, OwnKeys, Secret, Secrets};
pub use servers::{ApprovedServer, Servers};
pub use settings::{MAX_SETTING_TEXT, SettingChange, SettingValue, Settings, declared_settings};
pub use transaction::PlatformTransaction;
pub use webhooks::{Hook, HookRefusal, OpenedHook, Report, Webhooks};
pub use work::{Claim, Delivery, NewJob, Work, WorkQueue, WorkRest};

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
