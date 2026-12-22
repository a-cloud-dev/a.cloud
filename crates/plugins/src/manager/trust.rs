use super::{InstallOptions, PluginManager};
use crate::error::{PluginError, Result};
use crate::package::{ExtractedPackage, PackageSignature, verify_and_extract, verify_signature};

impl PluginManager {
    pub(super) async fn verify_trusted(
        &self,
        bytes: &[u8],
        signature_hex: &str,
        options: &InstallOptions,
    ) -> Result<ExtractedPackage> {
        let registries = self.cloud.plugins.list_registries().await?;
        let source = options.source_registry_id.as_deref();
        let mut trusted = registries
            .iter()
            .filter(|registry| registry.enabled && source.is_none_or(|id| registry.id == id))
            .map(|registry| registry.public_key_ed25519.trim())
            .filter(|key| !key.is_empty())
            .peekable();
        if trusted.peek().is_none() {
            return Err(PluginError::InvalidSignature(
                "no trusted signing key is configured: add the publisher's registry with its public key first".to_owned(),
            ));
        }
        let public_key_hex = trusted
            .find(|key| verify_signature(bytes, key, signature_hex).is_ok())
            .ok_or_else(|| {
                PluginError::InvalidSignature(
                    "the package is not signed by a trusted key".to_owned(),
                )
            })?;
        let signature = PackageSignature {
            public_key_hex,
            signature_hex,
        };
        verify_and_extract(bytes, options.expected_sha256.as_deref(), signature)
    }
}
