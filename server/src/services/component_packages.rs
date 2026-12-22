use acloud_core::Cloud;
use acloud_core::plugins::{
    ComponentArtifact, ComponentError, ComponentImport, ComponentStaging, InstalledPlugin,
    PluginRegistry,
};
use acloud_plugins::package::verify_component_package;
use acloud_plugins::{PluginError, RegistryPackageEntry};
use acloud_runtime::{ComponentShape, InterfaceKind, Limits};
use bytes::Bytes;
use futures_util::stream;

pub(crate) struct TrustedAuthority(String);

#[derive(Debug, thiserror::Error)]
pub(crate) enum StagingError {
    #[error(transparent)]
    Package(#[from] PluginError),
    #[error(transparent)]
    Component(#[from] ComponentError),
    #[error("{0}")]
    Refused(String),
}

impl From<acloud_core::Error> for StagingError {
    fn from(error: acloud_core::Error) -> Self {
        Self::Component(error.into())
    }
}

pub(crate) async fn trusted_authority(
    cloud: &Cloud,
    registry: &PluginRegistry,
) -> Result<TrustedAuthority, StagingError> {
    let candidate = registry.public_key_ed25519.trim().to_ascii_lowercase();
    if !registry.enabled
        || candidate.len() != 64
        || !candidate.bytes().all(|b| b.is_ascii_hexdigit())
        || !cloud
            .plugins
            .is_component_authority_trusted(&candidate)
            .await?
    {
        return Err(denied(
            "component registry signing authority is not trusted",
        ));
    }
    Ok(TrustedAuthority(candidate))
}

pub(crate) async fn stage_registry_package(
    cloud: &Cloud,
    registry: &PluginRegistry,
    entry: &RegistryPackageEntry,
    authority: &TrustedAuthority,
    actor: i64,
    bytes: &[u8],
) -> Result<InstalledPlugin, StagingError> {
    if entry.runtime != "component"
        || !registry.enabled
        || !registry
            .public_key_ed25519
            .trim()
            .eq_ignore_ascii_case(&authority.0)
    {
        return Err(denied("component staging is not authorized"));
    }
    let authority = authority.0.as_str();
    let admitted =
        verify_component_package(bytes, &entry.sha256, authority, &entry.signature_ed25519)?;
    let manifest = admitted.manifest();
    if (manifest.id.as_str(), manifest.version.as_str()) != (&*entry.id, &*entry.version) {
        return Err(PluginError::InvalidPackage(
            "signed component identity differs from the selected registry entry".to_owned(),
        )
        .into());
    }
    let manifest_json = serde_json::to_value(manifest)
        .map_err(|error| PluginError::InvalidManifest(error.to_string()))?;
    let (imports, exports) = interfaces(admitted.component()).await?;
    let limit = Limits::default().max_component_bytes;
    let stored = cloud
        .blobs
        .store(
            stream::iter([Ok::<Bytes, std::io::Error>(Bytes::copy_from_slice(
                admitted.component(),
            ))]),
            i64::try_from(limit).ok(),
        )
        .await?;
    let is_staged = cloud
        .plugins
        .stage_component_artifact(&ComponentStaging {
            artifact: ComponentArtifact {
                plugin_id: &manifest.id,
                version: &manifest.version,
                digest: admitted.sha256(),
                blob_hash: &stored.hash,
                authority,
            },
            manifest: &manifest_json,
            imports: &imports,
            exports: &exports,
            registry_id: Some(&registry.id),
            actor: Some(actor),
        })
        .await?;
    if !is_staged {
        return Err(denied("component admission is no longer authorized"));
    }
    cloud
        .plugins
        .get_plugin(&manifest.id)
        .await?
        .ok_or_else(|| PluginError::NotFound(manifest.id.clone()).into())
}

pub(crate) async fn interfaces(
    component: &[u8],
) -> Result<(Vec<ComponentImport>, Vec<String>), StagingError> {
    let component = component.to_vec();
    let shape = tokio::task::spawn_blocking(move || {
        acloud_runtime::inspect(&component, &Limits::default())
    })
    .await
    .map_err(|_| StagingError::Refused("component inspection stopped".to_owned()))?
    .map_err(|error| StagingError::Refused(error.to_string()))?;
    declared(&shape)
}

fn declared(shape: &ComponentShape) -> Result<(Vec<ComponentImport>, Vec<String>), StagingError> {
    if let Some(platform) = shape
        .imports
        .iter()
        .find(|import| import.kind == InterfaceKind::Platform)
    {
        return Err(StagingError::Refused(format!(
            "{}: platform capabilities are not available to plugins yet",
            platform.name
        )));
    }
    let imports = shape
        .imports
        .iter()
        .filter(|import| {
            import.kind == InterfaceKind::Business && import.function_names().next().is_some()
        })
        .map(|import| ComponentImport::new(import.name.clone(), true))
        .collect();
    let exports = shape
        .exports
        .iter()
        .filter(|export| export.kind == InterfaceKind::Business)
        .map(|export| export.name.clone())
        .collect();
    Ok((imports, exports))
}

fn denied(reason: &str) -> StagingError {
    PluginError::CapabilityDenied(reason.to_owned()).into()
}
