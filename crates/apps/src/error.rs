use super::door::Stopped;
use super::resolve::ResolveError;

#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    #[error(transparent)]
    Resolve(#[from] ResolveError),
    #[error("the scope is at revision {actual}, not {expected}")]
    Conflict { expected: i64, actual: i64 },
    #[error("{plugin} has no staged artifact {digest}")]
    UnknownArtifact { plugin: String, digest: String },
    #[error("generation {generation} is not retained")]
    UnknownGeneration { generation: i64 },
    #[error("{plugin} belongs to another signing authority")]
    ForeignPublisher { plugin: String },
    #[error(
        "Another publisher's app named {plugin} left its data here. Delete that data in the App Store first."
    )]
    LeftData { plugin: String },
    #[error("component admission is no longer authorized")]
    AdmissionRefused,
    #[error("{plugin} already answers {claim}")]
    Claimed { claim: String, plugin: String },
    #[error("the artifact does not declare this")]
    NotDeclared,
    #[error("this version of a.cloud does not support the permission {capability}")]
    UnsupportedCapability { capability: String },
    #[error("port {port} is already used by {app}")]
    PortTaken { port: String, app: String },
    #[error("{name} is managed by {manager}. Change it in the file.")]
    Managed { name: String, manager: String },
    #[error("{name} is in the set {set} of the same manager.")]
    InSet { name: String, set: String },
    #[error(
        "{name} is installed, but not managed by this file. Take it in first, or leave it out."
    )]
    NotTaken { name: String },
    #[error("{0}")]
    Stopped(Box<Stopped>),
    #[error("This key may not allow anything new. An administrator has to allow: {what}")]
    NeedsApproval { what: String },
    #[error(transparent)]
    Core(#[from] acloud_base::Error),
}

impl From<sqlx::Error> for ComponentError {
    fn from(error: sqlx::Error) -> Self {
        Self::Core(error.into())
    }
}

impl ComponentError {
    pub const fn is_of_management(&self) -> bool {
        matches!(
            self,
            Self::Managed { .. }
                | Self::InSet { .. }
                | Self::NotTaken { .. }
                | Self::Stopped(_)
                | Self::NeedsApproval { .. }
        )
    }
}

impl From<ComponentError> for acloud_rights::Error {
    fn from(error: ComponentError) -> Self {
        match error {
            ComponentError::Core(error) => error.into(),
            other => Self::Conflict(other.to_string()),
        }
    }
}

impl From<ComponentError> for acloud_store::Error {
    fn from(error: ComponentError) -> Self {
        match error {
            ComponentError::Core(error) => Self::Base(error),
            other => Self::Conflict(other.to_string()),
        }
    }
}
