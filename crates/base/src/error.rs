use std::io;

pub const BEING_DELETED: &str = "this account is being deleted";
pub const RECEIVES_FILES: &str = "this account receives the files of a deleted one";
const ACCOUNT_RECEIVES: &str = "AC002";
const ACCOUNT_IS_LEAVING: &str = "AC001";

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
    #[error("too many open rooms")]
    RoomsFull,
    #[error("the server is busy, retry shortly")]
    Busy,
    #[error("the resource is locked")]
    Locked,
    #[error("the file changed in the meantime")]
    Changed,
    #[error(transparent)]
    Body(#[from] crate::BrokenBody),
    #[error("storage failure")]
    Io(#[from] io::Error),
    #[error("database failure")]
    Database(#[source] sqlx::Error),
    #[error("the file store failed")]
    Storage { is_write: bool },
    #[error("password hashing failed")]
    Hashing(#[from] bcrypt::BcryptError),
    #[error("a background worker stopped")]
    WorkerStopped,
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
            sqlx::Error::Database(ref failure)
                if failure.code().as_deref() == Some(ACCOUNT_IS_LEAVING) =>
            {
                Self::invalid("user", BEING_DELETED)
            }
            sqlx::Error::Database(ref failure)
                if failure.code().as_deref() == Some(ACCOUNT_RECEIVES) =>
            {
                Self::invalid("user", RECEIVES_FILES)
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

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::Error;

    #[test]
    fn a_database_failure_names_its_cause() {
        let failure = Error::from(sqlx::Error::WorkerCrashed);

        assert_eq!(
            failure.source().map(ToString::to_string),
            Some(sqlx::Error::WorkerCrashed.to_string())
        );
    }
}
