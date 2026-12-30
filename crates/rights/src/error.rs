#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("denied")]
    Denied,
    #[error("not found")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Refused(Box<acloud_base::Refused>),
    #[error("{0}")]
    Limit(String),
    #[error("unavailable")]
    Unavailable,
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(%error, "a platform capability failed in the database");
        Self::Unavailable
    }
}

impl From<acloud_base::Error> for Error {
    fn from(error: acloud_base::Error) -> Self {
        use acloud_base::Error as Base;
        match error {
            Base::NotFound => Self::NotFound,
            Base::Forbidden | Base::Unauthorized => Self::Denied,
            Base::Changed => Self::Conflict("changed".into()),
            Base::AlreadyExists(name) => Self::Conflict(format!("{name} already exists")),
            Base::Invalid { field, reason } => Self::Invalid(format!("{field}: {reason}")),
            Base::QuotaExceeded => Self::Limit("the quota is used up".into()),
            error @ (Base::Locked | Base::ParentMissing) => Self::Conflict(error.to_string()),
            error @ (Base::TeamFolderFull(_) | Base::Throttled) => Self::Limit(error.to_string()),
            other => {
                tracing::error!(error = %other, "a platform capability failed in the core");
                Self::Unavailable
            }
        }
    }
}

impl From<acloud_store::Error> for Error {
    fn from(error: acloud_store::Error) -> Self {
        use acloud_store::Error as Store;
        match error {
            Store::Denied => Self::Denied,
            Store::NotFound => Self::NotFound,
            Store::Refused(refused) => Self::Refused(refused),
            Store::Invalid(reason) => Self::Invalid(reason),
            Store::Conflict(reason) => Self::Conflict(reason),
            Store::Limit(reason) => Self::Limit(reason),
            Store::Unavailable => Self::Unavailable,
            Store::Base(error) => error.into(),
        }
    }
}
