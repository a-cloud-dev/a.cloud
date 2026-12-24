mod audit;
mod authorization;
mod blobs;
mod channel;
mod chat;
mod directory;
mod drive;
mod finding;
mod grant;
mod hooks;
mod hosts;
mod identity;
mod indexing;
mod live;
mod log;
mod mail;
mod notices;
mod reservations;
mod rights_changes;
mod secret_admin;
mod secrets;
mod server_admin;
mod servers;
mod settings;
mod signing;
pub mod sql;
mod staged;
mod transaction;
mod uploads;
mod work;

pub use authorization::{
    Accessible, AccessiblePage, Grantee, MAX_PAGE, MAX_PEOPLE, Member, PeopleAsked, PeoplePage,
    PersonActions, Resource, ResourceShare, RoomGuard, RoomRight, RoomRights, Watcher,
};
pub use blobs::{CallBlobs, PluginBlob};
pub use channel::{
    Appended, Backlog, LIVE_ROOMS, LiveDocument, LiveMember, LiveOp, LiveRooms, MAX_BATCH_BYTES,
    MAX_BATCH_OPS, MAX_PRESENCE_BYTES, MAX_SIGNAL_BYTES, MAX_SNAPSHOT_BYTES, Membership, Room,
    RoomEvent, RoomNotice,
};
pub use chat::{Addressed, Performed};
pub use chat::{
    CALL_DEVICE, CALL_MEMBER, ChatAction, ChatCall, ChatCaller, ChatChanges, ChatContent,
    ChatDetails, ChatDone, ChatEvent, ChatMember, ChatMembershipChange, ChatMessage, ChatNotify,
    ChatPosition, ChatReaction, ChatRoom, ChatRoomPage, ChatServer, ChatSettings, ChatTimeline,
    NewChat, PORT_DEVICE,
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
pub use live::{Following, LiveChange, LiveSubject, PluginChanges, now_millis};
pub use log::{Level, LogLine};
pub use mail::{
    MailAction, MailAddressee, MailAddresses, MailAttachment, MailChanges, MailDisplay, MailDraft,
    MailHeader, MailIdentity, MailMailbox, MailMessage, MailPart, MailQuery, MailRule, MailSource,
    MailThread, MailVacation, MailView, Marks, Selection, SendRequest, Submitted, ThreadChange,
    ThreadPage,
};
pub use notices::Notice;
pub use rights_changes::RightsChanges;
pub use secret_admin::NewSecret;
pub use secrets::Secret;
pub use servers::ApprovedServer;
pub use settings::{SettingValue, declared_settings};
pub use staged::{BlobUpload, MAX_UPLOAD_BYTES};
pub use transaction::PlatformTransaction;
pub use uploads::{PluginFile, Uploader};
pub use work::{Claim, Delivery, NewJob, Work};

use sqlx::PgPool;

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
    db: PgPool,
    reservations: reservations::Reservations,
    blobs: Option<std::sync::Arc<crate::Blobs>>,
    mail: Option<crate::mail::Mail>,
    chat: Option<chat::ChatPort>,
    has_calls: bool,
    vault: Option<std::sync::Arc<dyn sql::SecretVault>>,
    files: Option<crate::files::Files>,
    painter: Option<std::sync::Arc<dyn crate::files::PreviewPainter>>,
    public_url: std::sync::Arc<str>,
}

impl Capabilities {
    pub fn new(db: PgPool) -> Self {
        Self {
            db,
            reservations: reservations::Reservations::default(),
            blobs: None,
            mail: None,
            chat: None,
            has_calls: false,
            vault: None,
            files: None,
            painter: None,
            public_url: "".into(),
        }
    }

    pub fn with_public_url(self, url: &str) -> Self {
        Self {
            public_url: url.trim_end_matches('/').into(),
            ..self
        }
    }

    pub fn with_calls(self, is_on: bool) -> Self {
        Self {
            has_calls: is_on,
            ..self
        }
    }
}
