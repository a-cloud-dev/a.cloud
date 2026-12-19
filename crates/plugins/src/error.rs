use thiserror::Error;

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
    #[error("zone restricted: requires {required_zone}")]
    ZoneRestricted {
        required_zone: String,
        zone_label: String,
    },
    #[error("plugin execution exceeded fuel limit")]
    FuelExhausted,
    #[error("plugin not found: {0}")]
    NotFound(String),
    #[error("plugin runtime error: {0}")]
    Runtime(String),
    #[cfg(feature = "runtime")]
    #[error(transparent)]
    Core(#[from] acloud_core::Error),
}

pub type Result<T> = std::result::Result<T, PluginError>;
