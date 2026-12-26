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
    Limit(String),
    #[error("unavailable")]
    Unavailable,
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(%error, "a rights statement failed in the database");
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
            other => {
                tracing::error!(error = %other, "a rights call failed below");
                Self::Unavailable
            }
        }
    }
}
