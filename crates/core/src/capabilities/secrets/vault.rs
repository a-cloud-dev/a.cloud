use std::sync::Arc;

use acloud_store::SecretVault;

use crate::capabilities::{CapabilityError, CapabilityResult};

#[derive(Clone)]
pub(in crate::capabilities) struct Vault(Arc<dyn SecretVault>);

impl Vault {
    pub fn new(vault: Arc<dyn SecretVault>) -> Self {
        Self(vault)
    }

    pub fn seal(&self, text: &str) -> CapabilityResult<String> {
        self.0.seal(text).map_err(|_| CapabilityError::Unavailable)
    }

    pub fn open(&self, sealed: &str) -> CapabilityResult<String> {
        self.0
            .open(sealed)
            .map_err(|_| CapabilityError::Unavailable)
    }
}
