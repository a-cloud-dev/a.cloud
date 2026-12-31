use super::index_age::IndexFault;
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
    #[error("{plugin} is only updated from the registry it came from")]
    OtherSource { plugin: String },
    #[error("The registry withdrew this version of {plugin}.")]
    Withdrawn { plugin: String },
    #[error(transparent)]
    Index(#[from] IndexFault),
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
    #[error(transparent)]
    Core(#[from] acloud_base::Error),
}

impl From<sqlx::Error> for ComponentError {
    fn from(error: sqlx::Error) -> Self {
        Self::Core(error.into())
    }
}
