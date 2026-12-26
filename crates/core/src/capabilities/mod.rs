pub mod audit;
pub mod authorization;
pub mod covering;
pub mod grant;
pub mod identity;

pub use authorization::{
    Accessible, AccessiblePage, Grantee, HeldRoom, HeldStream, LiveSubject, MAX_PAGE, MAX_PEOPLE,
    Member, PeopleAsked, PeoplePage, PersonActions, Resource, ResourceShare, Resources, RoomGuard,
    RoomRight, RoomRights, RoomStanding, StreamStanding, Watcher,
};
pub use grant::FREE_INTERFACES;
pub use identity::{Actor, ActorKind, Person};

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
