use acloud_base::Error;
use acloud_files::Entry;
use serde_json::Value;

pub struct Done {
    pub text: String,
    pub data: Value,
    pub audit: String,
    pub pictures: Vec<Entry>,
}

#[derive(Debug)]
pub enum Refused {
    Denied(String),
    Invalid(String),
    Failed(String),
}

impl Refused {
    pub fn message(&self) -> &str {
        match self {
            Self::Denied(text) | Self::Invalid(text) | Self::Failed(text) => text,
        }
    }

    pub const fn outcome(&self) -> &'static str {
        match self {
            Self::Denied(_) => "denied",
            Self::Invalid(_) => "invalid",
            Self::Failed(_) => "failed",
        }
    }

    pub fn outside() -> Self {
        Self::Denied("that item is not inside the folders this agent may use".to_owned())
    }
}

impl From<Error> for Refused {
    fn from(error: Error) -> Self {
        match error {
            Error::NotFound | Error::Forbidden | Error::ParentMissing => {
                Self::Denied("not found, or not allowed".to_owned())
            }
            Error::Invalid { reason, .. } => Self::Invalid(reason),
            Error::AlreadyExists(name) => Self::Invalid(format!("{name} already exists")),
            Error::QuotaExceeded => Self::Failed("the storage quota is used up".to_owned()),
            Error::Changed => Self::Failed("the file changed in the meantime".to_owned()),
            other => {
                tracing::warn!(%other, "an agent call failed");
                Self::Failed("the request could not be completed".to_owned())
            }
        }
    }
}

pub type Outcome = Result<Done, Refused>;
