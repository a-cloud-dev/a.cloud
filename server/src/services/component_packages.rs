use acloud_core::Cloud;
use acloud_core::plugins::{
    ActiveComponentBinding, ComponentArtifact, ComponentBinding, InstalledPlugin, PluginRegistry,
};
use acloud_plugins::package::verify_component_package;
use acloud_plugins::{PluginError, RegistryPackageEntry, Result};
use bytes::Bytes;
use futures_util::stream;
use tokio::io::AsyncReadExt;

const MAX_COMPONENT_BYTES: i64 = 48 * 1024 * 1024;

pub(crate) struct TrustedAuthority(String);

pub(crate) async fn trusted_authority(
    cloud: &Cloud,
    registry: &PluginRegistry,
) -> Result<TrustedAuthority> {
    let candidate = registry.public_key_ed25519.trim().to_ascii_lowercase();
    if !registry.enabled
        || candidate.len() != 64
        || !candidate.bytes().all(|b| b.is_ascii_hexdigit())
        || !cloud
            .plugins
            .is_component_authority_trusted(&candidate)
            .await?
    {
        return Err(PluginError::CapabilityDenied(
            "component registry signing authority is not trusted".to_owned(),
        ));
    }
    Ok(TrustedAuthority(candidate))
}

/// Operator-side install: the key always comes from the registered source, never the request
/// body or manifest. Trust is rechecked in the staging transaction, after cryptographic verification.
pub(crate) async fn stage_registry_package(
    cloud: &Cloud,
    registry: &PluginRegistry,
    entry: &RegistryPackageEntry,
    authority: &TrustedAuthority,
    actor: i64,
    bytes: &[u8],
) -> Result<InstalledPlugin> {
    if entry.runtime != "component"
        || !registry.enabled
        || !registry
            .public_key_ed25519
            .trim()
            .eq_ignore_ascii_case(&authority.0)
    {
        return Err(denied_binding());
    }
    let authority = authority.0.as_str();
    let admitted =
        verify_component_package(bytes, &entry.sha256, authority, &entry.signature_ed25519)?;
    let manifest = admitted.manifest();
    if (manifest.id.as_str(), manifest.version.as_str()) != (&*entry.id, &*entry.version) {
        return Err(PluginError::InvalidPackage(
            "signed component identity differs from the selected registry entry".to_owned(),
        ));
    }
    let manifest_json = serde_json::to_value(manifest)
        .map_err(|error| PluginError::InvalidManifest(error.to_string()))?;
    let stored = cloud
        .blobs
        .store(
            stream::iter([Ok::<Bytes, std::io::Error>(Bytes::copy_from_slice(
                admitted.component(),
            ))]),
            Some(MAX_COMPONENT_BYTES),
        )
        .await?;
    if !cloud
        .plugins
        .stage_component_artifact_with_manifest(
            ComponentArtifact {
                plugin_id: &manifest.id,
                version: &manifest.version,
                digest: admitted.sha256(),
                blob_hash: &stored.hash,
                authority,
            },
            &manifest_json,
            Some(&registry.id),
            Some(actor),
        )
        .await?
    {
        return Err(PluginError::CapabilityDenied(
            "component admission is no longer authorized".to_owned(),
        ));
    }
    cloud
        .plugins
        .get_plugin(&manifest.id)
        .await?
        .ok_or_else(|| PluginError::NotFound(manifest.id.clone()))
}

/// The first read authorizes preparation of this exact pair, but does not publish an active
/// binding. The runtime must prove actual Wasmtime type compatibility before committing the CAS.
pub(crate) async fn approved_pair(
    cloud: &Cloud,
    binding: ComponentBinding<'_>,
) -> Result<(i64, ComponentPair)> {
    let revision = cloud
        .plugins
        .component_activation_revision(binding.consumer)
        .await?
        .ok_or_else(denied_binding)?;
    let snapshot = cloud
        .plugins
        .approved_component_binding(binding)
        .await?
        .ok_or_else(denied_binding)?;
    load_pair(cloud, snapshot)
        .await
        .map(|pair| (revision, pair))
}

/// For restart recovery only. Every new invocation must also match a fresh database snapshot,
/// with actor/tenant/resource access decided independently by the Laravel request entry point.
pub(crate) async fn active_pair(
    cloud: &Cloud,
    consumer: &str,
    interface: &str,
) -> Result<ComponentPair> {
    let snapshot = cloud
        .plugins
        .active_component_binding(consumer, interface)
        .await?
        .ok_or_else(denied_binding)?;
    load_pair(cloud, snapshot).await
}

pub(crate) struct ComponentPair {
    pub(crate) snapshot: ActiveComponentBinding,
    pub(crate) consumer_bytes: Vec<u8>,
    pub(crate) provider_bytes: Vec<u8>,
}

async fn load_pair(cloud: &Cloud, snapshot: ActiveComponentBinding) -> Result<ComponentPair> {
    let (consumer_bytes, provider_bytes) = tokio::try_join!(
        read_component(cloud, &snapshot.consumer_blob_hash),
        read_component(cloud, &snapshot.provider_blob_hash),
    )?;
    Ok(ComponentPair {
        snapshot,
        consumer_bytes,
        provider_bytes,
    })
}

async fn read_component(cloud: &Cloud, hash: &str) -> Result<Vec<u8>> {
    let mut payload = Vec::new();
    cloud
        .blobs
        .open_blob(hash)
        .await?
        .take((MAX_COMPONENT_BYTES + 1) as u64)
        .read_to_end(&mut payload)
        .await
        .map_err(acloud_core::Error::from)?;
    if payload.is_empty()
        || payload.len() as i64 > MAX_COMPONENT_BYTES
        || blake3::hash(&payload).to_hex().as_str() != hash
    {
        return Err(PluginError::InvalidPackage(
            "staged component blob failed content verification".to_owned(),
        ));
    }
    Ok(payload)
}

fn denied_binding() -> PluginError {
    PluginError::CapabilityDenied("component binding is not authorized".to_owned())
}

/// Compare the exact selected generation immediately before the runtime enters a fresh Store.
/// Actor/tenant/resource access is not conveyed by a binding and must also be authorized.
pub(crate) async fn require_active(cloud: &Cloud, expected: &ActiveComponentBinding) -> Result<()> {
    let actual = cloud
        .plugins
        .active_component_binding(&expected.consumer, &expected.interface_id)
        .await?;
    if actual.as_ref() != Some(expected) {
        return Err(denied_binding());
    }
    Ok(())
}
