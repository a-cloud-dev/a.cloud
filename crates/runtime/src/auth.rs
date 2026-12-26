use async_trait::async_trait;

use crate::types::{Caller, Digest, GenerationId, PluginId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HopRequest {
    pub caller: Caller,
    pub generation: GenerationId,
    pub consumer: PluginId,
    pub consumer_digest: Digest,
    pub interface: String,
    pub function: String,
    pub chain: Vec<PluginId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryRequest {
    pub caller: Caller,
    pub generation: GenerationId,
    pub plugin: PluginId,
    pub digest: Digest,
    pub interface: String,
    pub function: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    pub plugin: PluginId,
    pub digest: Digest,
    pub export: String,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{reason}")]
pub struct Denial {
    pub reason: String,
    pub is_unavailable: bool,
    pub is_provider_gone: bool,
}

impl Denial {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            is_unavailable: false,
            is_provider_gone: false,
        }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            is_unavailable: true,
            ..Self::new(reason)
        }
    }

    pub fn provider_gone(reason: impl Into<String>) -> Self {
        Self {
            is_provider_gone: true,
            ..Self::unavailable(reason)
        }
    }
}

#[async_trait]
pub trait Authorizer: Send + Sync + 'static {
    async fn authorize_entry(&self, entry: &EntryRequest) -> Result<(), Denial>;

    async fn authorize(&self, hop: &HopRequest) -> Result<Provider, Denial>;
}
