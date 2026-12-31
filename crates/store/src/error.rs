#[derive(Debug, thiserror::Error)]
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
    #[error(transparent)]
    Base(#[from] acloud_base::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Base(error.into())
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Base(error.into())
    }
}

impl From<Error> for acloud_base::Error {
    fn from(error: Error) -> Self {
        match error {
            Error::Base(error) => error,
            other => Self::invalid("store", other.to_string()),
        }
    }
}

pub(crate) fn sql_state(error: &sqlx::Error) -> Option<String> {
    error
        .as_database_error()
        .and_then(|found| found.code())
        .map(|code| code.into_owned())
}

pub(crate) fn map(error: sqlx::Error) -> Error {
    let Some(state) = sql_state(&error) else {
        return match error {
            sqlx::Error::PoolTimedOut => Error::Limit("no database connection is free".into()),
            other => other.into(),
        };
    };
    match state.as_str() {
        "23505" => Error::Conflict(constraint(&error, "unique")),
        "23503" => Error::Conflict(constraint(&error, "foreign key")),
        "40001" | "40P01" => Error::Conflict("concurrent change, try again".into()),
        "57014" => Error::Limit("the statement ran too long".into()),
        "55P03" => Error::Limit("a lock was not free in time".into()),
        "25P03" => Error::Limit("the transaction was idle too long".into()),
        "25006" | "42501" => Error::Denied,
        "53100" | "53200" | "53300" | "53400" | "54000" => {
            Error::Limit(format!("database limit (SQLSTATE {state})"))
        }
        code if code.starts_with("22") || code.starts_with("23") => {
            Error::Invalid(format!("the value was refused (SQLSTATE {state})"))
        }
        code if code.starts_with("42") || code.starts_with("0A") => {
            Error::Invalid(format!("the statement was refused (SQLSTATE {state})"))
        }
        _ => error.into(),
    }
}

fn constraint(error: &sqlx::Error, kind: &str) -> String {
    let name = error
        .as_database_error()
        .and_then(|found| found.constraint())
        .unwrap_or_default();
    format!("{kind} constraint {name} is violated")
}
