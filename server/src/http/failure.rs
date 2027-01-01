use acloud_base::passwords::RULE_UNREAD;
use acloud_base::{BEING_DELETED, BrokenBody, Error as CoreError, RECEIVES_FILES};
use acloud_people::position::{DELIVERED, MAX_POSITION};
use laravel::http::{IntoResponse, Response};
use laravel::validation::InvalidInput;

const INSUFFICIENT_STORAGE: u16 = 507;
const PRECONDITION_FAILED: u16 = 412;
const LOCKED: u16 = 423;
pub const BUSY_SECONDS: &str = "5";
const NOT_STORED: &str = "The file could not be stored. Try again later.";
const NOT_READ: &str = "The file could not be read. Try again later.";
const ALREADY_EXISTS: &str = "already_exists";

pub type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("there is no room or time for this now")]
pub struct Crowded;

#[derive(Debug)]
pub struct Failure(laravel::Error);

impl Failure {
    pub fn on_field(error: CoreError, field: &'static str) -> Self {
        match error {
            CoreError::AlreadyExists(_) => Self::invalid(field, ALREADY_EXISTS),
            other => other.into(),
        }
    }

    pub fn crowded(status: u16) -> Self {
        Self(laravel::Error::new(status, Crowded))
    }

    pub fn invalid(field: &str, message: impl Into<String>) -> Self {
        Self(InvalidInput::new().with(field, message).into())
    }
}

impl From<CoreError> for Failure {
    fn from(error: CoreError) -> Self {
        Self(match error {
            CoreError::NotFound => laravel::abort(404),
            CoreError::Forbidden => laravel::abort(403),
            CoreError::Unauthorized => laravel::abort_with(401, "wrong credentials"),
            CoreError::ParentMissing => {
                laravel::abort_with(404, "the parent folder does not exist")
            }
            CoreError::AlreadyExists(_) => InvalidInput::new().with("name", ALREADY_EXISTS).into(),
            CoreError::Invalid { field, reason } => InvalidInput::new()
                .with(field, invalid_code(field, &reason))
                .into(),
            CoreError::TeamFolderFull(name) => laravel::abort_with(
                INSUFFICIENT_STORAGE,
                format!("the team folder {name} is full"),
            ),
            CoreError::QuotaExceeded => {
                laravel::abort_with(INSUFFICIENT_STORAGE, "storage quota exceeded")
            }
            CoreError::Throttled => laravel::abort_with(429, "too many attempts, retry later"),
            CoreError::RoomsFull => laravel::abort_with(429, "too many open rooms"),
            CoreError::Busy => {
                laravel::Error::new(503, Crowded).with_header("retry-after", BUSY_SECONDS)
            }
            CoreError::Locked => laravel::abort_with(LOCKED, "locked"),
            CoreError::Changed => {
                laravel::abort_with(PRECONDITION_FAILED, "the file changed in the meantime")
            }
            CoreError::Storage { is_write } => {
                laravel::abort_with(502, if is_write { NOT_STORED } else { NOT_READ })
            }
            CoreError::Body(broken) => {
                let status = match broken {
                    BrokenBody::TimedOut => 408,
                    BrokenBody::CutShort => 400,
                };
                laravel::abort_with(status, broken.to_string())
            }
            other => laravel::Error::new(500, other),
        })
    }
}

impl From<laravel::Error> for Failure {
    fn from(error: laravel::Error) -> Self {
        Self(error)
    }
}

impl From<Failure> for laravel::Error {
    fn from(failure: Failure) -> Self {
        failure.0
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        self.0.into_response()
    }
}

const TOO_SHORT: &str = "use at least ";

fn invalid_code(field: &str, reason: &str) -> String {
    match (field, reason) {
        ("password", RULE_UNREAD) => "cloud_unreachable".to_owned(),
        ("password", reason) if reason.starts_with(TOO_SHORT) => {
            let minimum = reason[TOO_SHORT.len()..].split(' ').next();
            format!("password_too_short:{}", minimum.unwrap_or_default())
        }
        ("password", reason) if reason.starts_with("use at most") => {
            "password_too_long:72".to_owned()
        }
        ("username", _) => "username_invalid".to_owned(),
        ("user", BEING_DELETED) => "account_being_deleted".to_owned(),
        ("user", RECEIVES_FILES) => "account_receives_files".to_owned(),
        ("user", _) => "last_administrator".to_owned(),
        ("name", "forbidden name") => "name_forbidden".to_owned(),
        ("name", _) => "name_invalid".to_owned(),
        ("title" | "department", DELIVERED) => "from_single_sign_on".to_owned(),
        ("title" | "department", _) => format!("max_length:{MAX_POSITION}"),
        _ => "invalid".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_password_that_could_not_be_checked_is_not_called_wrong() {
        assert_eq!(invalid_code("password", RULE_UNREAD), "cloud_unreachable");
    }

    #[test]
    fn an_account_on_its_way_out_is_not_called_the_last_administrator() {
        assert_eq!(invalid_code("user", BEING_DELETED), "account_being_deleted");
        assert_eq!(
            invalid_code("user", RECEIVES_FILES),
            "account_receives_files"
        );
    }
}
