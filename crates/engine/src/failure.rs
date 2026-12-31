use acloud_apps::ComponentError;

use super::platform::SchemaFailure;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error(transparent)]
    Component(#[from] ComponentError),
    #[error(transparent)]
    Core(#[from] acloud_base::Error),
    #[error(transparent)]
    Schema(#[from] SchemaFailure),
    #[error(transparent)]
    Call(acloud_runtime::Error),
    #[error(transparent)]
    Capability(#[from] acloud_rights::Error),
    #[error("the generation could not be prepared: {0}")]
    Prepare(acloud_runtime::Error),
    #[error("a staged component blob failed content verification")]
    Corrupt,
    #[error("no app is installed")]
    NoApps,
    #[error("no component generation is serving")]
    NotServing,
    #[error("the component runtime is not running")]
    Stopped,
    #[error("the plugin has no HTTP endpoint")]
    NoEndpoint,
    #[error("the plugin returned a malformed response")]
    Malformed,
    #[error("{0}")]
    Lifecycle(String),
    #[error("{error}")]
    SourcesStay {
        error: Box<Failure>,
        sources: Vec<String>,
    },
}
