use std::sync::Arc;

use crate::capabilities::sql::SecretVault;
use crate::capabilities::{CapabilityError, CapabilityResult};

#[derive(Clone, Default)]
pub(in crate::capabilities) struct Vault(Option<Arc<dyn SecretVault>>);

impl Vault {
    pub fn new(vault: Arc<dyn SecretVault>) -> Self {
        Self(Some(vault))
    }

    pub fn seal(&self, text: &str) -> CapabilityResult<String> {
        let sealed = self.inner()?.seal(text);
        sealed.map_err(|_| CapabilityError::Unavailable)
    }

    pub fn open(&self, sealed: &str) -> CapabilityResult<String> {
        let opened = self.inner()?.open(sealed);
        opened.map_err(|_| CapabilityError::Unavailable)
    }

    fn inner(&self) -> CapabilityResult<&dyn SecretVault> {
        self.0.as_deref().ok_or(CapabilityError::Unavailable)
    }
}
