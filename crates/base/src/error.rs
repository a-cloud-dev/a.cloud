use std::io;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not found")]
    NotFound,
    #[error("permission denied")]
    Forbidden,
    #[error("wrong credentials")]
    Unauthorized,
    #[error("the parent folder does not exist")]
    ParentMissing,
    #[error("{0} already exists")]
    AlreadyExists(String),
    #[error("invalid {field}: {reason}")]
    Invalid { field: &'static str, reason: String },
    #[error("storage quota exceeded")]
    QuotaExceeded,
    #[error("the team folder {0} is full")]
    TeamFolderFull(String),
    #[error("too many attempts, retry later")]
    Throttled,
    #[error("the server is busy, retry shortly")]
    Busy,
    #[error("the resource is locked")]
    Locked,
    #[error("the file changed in the meantime")]
    Changed,
    #[error(transparent)]
    Body(#[from] BrokenBody),
    #[error("storage failure")]
    Io(#[from] io::Error),
    #[error("database failure")]
    Database(#[source] sqlx::Error),
    #[error("password hashing failed")]
    Hashing(#[from] bcrypt::BcryptError),
    #[error("a background worker stopped")]
    WorkerStopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BrokenBody {
    #[error("the body stopped arriving")]
    TimedOut,
    #[error("the body ended early")]
    CutShort,
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        match error {
            sqlx::Error::RowNotFound => Self::NotFound,
            sqlx::Error::PoolTimedOut => {
                tracing::warn!("no database connection was free in time");
                Self::Busy
            }
            sqlx::Error::Database(ref failure)
                if matches!(failure.code().as_deref(), Some("55P03" | "57014")) =>
            {
                Self::Throttled
            }
            other => Self::Database(other),
        }
    }
}

impl From<sqlx::migrate::MigrateError> for Error {
    fn from(error: sqlx::migrate::MigrateError) -> Self {
        Self::Database(error.into())
    }
}

impl Error {
    pub fn invalid(field: &'static str, reason: impl Into<String>) -> Self {
        Self::Invalid {
            field,
            reason: reason.into(),
        }
    }

    pub fn is_unique_violation(&self) -> bool {
        matches!(self, Self::Database(sqlx::Error::Database(error)) if error.is_unique_violation())
    }

    #[must_use]
    pub fn or_exists(self, name: &str) -> Self {
        if self.is_unique_violation() {
            Self::AlreadyExists(name.to_owned())
        } else {
            self
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
