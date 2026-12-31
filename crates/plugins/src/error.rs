use thiserror::Error;

use crate::registry::TokenFault;

#[derive(Debug, Error)]
pub enum PluginError {
    #[error("invalid plugin manifest: {0}")]
    InvalidManifest(String),
    #[error("invalid plugin package: {0}")]
    InvalidPackage(String),
    #[error("invalid package signature: {0}")]
    InvalidSignature(String),
    #[error("capability denied: {0}")]
    CapabilityDenied(String),
    #[error("plugin not found: {0}")]
    NotFound(String),
    #[error("plugin runtime error: {0}")]
    Runtime(String),
    #[error(transparent)]
    Token(#[from] TokenFault),
    #[error(transparent)]
    Core(#[from] acloud_base::Error),
}

pub type Result<T> = std::result::Result<T, PluginError>;
