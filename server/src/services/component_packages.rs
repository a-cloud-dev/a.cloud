use acloud_core::Cloud;
use acloud_core::capabilities::FREE_INTERFACES;
use acloud_core::capabilities::sql::{Migration, check_migrations};
use acloud_core::plugins::{
    ComponentArtifact, ComponentError, ComponentImport, ComponentStaging, InstalledPlugin,
    PluginRegistry,
};
use acloud_plugins::package::{ComponentAdmission, verify_component_package};
use acloud_plugins::{PluginError, PluginManifest, RegistryPackageEntry};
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
    require_staging(registry, entry, authority)?;
    let authority = authority.0.as_str();
    let admitted =
        verify_component_package(bytes, &entry.sha256, authority, &entry.signature_ed25519)?;
    let manifest = admitted.manifest();
    require_selected(manifest, entry)?;
    let manifest_json = document(manifest)?;
    let (imports, exports) = interfaces(admitted.component(), manifest).await?;
    let migrations = migrations(manifest, &admitted)?;
    let blob_hash = store_component(cloud, admitted.component()).await?;
    let is_staged = cloud
        .plugins
        .stage_component_artifact(&ComponentStaging {
            artifact: ComponentArtifact {
                plugin_id: &manifest.id,
                version: &manifest.version,
                digest: admitted.sha256(),
                blob_hash: &blob_hash,
                authority,
            },
            manifest: &manifest_json,
            imports: &imports,
            exports: &exports,
            migrations: &migrations,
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

fn require_staging(
    registry: &PluginRegistry,
    entry: &RegistryPackageEntry,
    authority: &TrustedAuthority,
) -> Result<(), StagingError> {
    let is_authorized = entry.runtime == "component"
        && registry.enabled
        && registry
            .public_key_ed25519
            .trim()
            .eq_ignore_ascii_case(&authority.0);
    if is_authorized {
        Ok(())
    } else {
        Err(denied("component staging is not authorized"))
    }
}

fn require_selected(
    manifest: &PluginManifest,
    entry: &RegistryPackageEntry,
) -> Result<(), StagingError> {
    if (manifest.id.as_str(), manifest.version.as_str()) == (&*entry.id, &*entry.version) {
        return Ok(());
    }
    Err(PluginError::InvalidPackage(
        "signed component identity differs from the selected registry entry".to_owned(),
    )
    .into())
}

fn document(manifest: &PluginManifest) -> Result<serde_json::Value, StagingError> {
    serde_json::to_value(manifest)
        .map_err(|error| PluginError::InvalidManifest(error.to_string()).into())
}

async fn store_component(cloud: &Cloud, component: &[u8]) -> Result<String, StagingError> {
    let limit = Limits::default().max_component_bytes;
    let bytes = Bytes::copy_from_slice(component);
    let stored = cloud
        .blobs
        .store(
            stream::iter([Ok::<Bytes, std::io::Error>(bytes)]),
            i64::try_from(limit).ok(),
        )
        .await?;
    Ok(stored.hash)
}

async fn interfaces(
    component: &[u8],
    manifest: &PluginManifest,
) -> Result<(Vec<ComponentImport>, Vec<String>), StagingError> {
    let component = component.to_vec();
    let shape = tokio::task::spawn_blocking(move || {
        acloud_runtime::inspect(&component, &Limits::default())
    })
    .await
    .map_err(|_| StagingError::Refused("component inspection stopped".to_owned()))?
    .map_err(|error| StagingError::Refused(error.to_string()))?;
    require_listed_platform_imports(&shape, manifest)?;
    Ok(declared(&shape, manifest))
}

fn is_offered(interface: &str) -> bool {
    acloud_platform::WIT
        .iter()
        .any(|(name, _)| interface == format!("acloud:platform/{name}@1.0.0"))
}

fn require_listed_platform_imports(
    shape: &ComponentShape,
    manifest: &PluginManifest,
) -> Result<(), StagingError> {
    let platform = shape.imports.iter().filter(|import| {
        import.kind == InterfaceKind::Platform && import.function_names().next().is_some()
    });
    for import in platform {
        let listed = import.name.split('@').next().unwrap_or_default();
        if !is_offered(&import.name) {
            return Err(refused(
                &import.name,
                "this platform interface does not exist",
            ));
        }
        let scopes = &manifest.capabilities.scopes;
        if !FREE_INTERFACES.contains(&listed) && !scopes.iter().any(|scope| scope == listed) {
            return Err(refused(
                &import.name,
                "the manifest does not list this import",
            ));
        }
    }
    Ok(())
}

fn refused(interface: &str, reason: &str) -> StagingError {
    StagingError::Refused(format!("{interface}: {reason}"))
}

const SEARCH_SOURCE: &str = "acloud:platform/search-source@";

fn is_optional(manifest: &PluginManifest, interface: &str) -> bool {
    let peer = interface
        .strip_prefix("plugin:")
        .and_then(|rest| rest.split_once('/'))
        .map(|(plugin, _)| plugin);
    peer.is_some_and(|peer| manifest.peers.optional.iter().any(|found| found == peer))
}

fn declared(
    shape: &ComponentShape,
    manifest: &PluginManifest,
) -> (Vec<ComponentImport>, Vec<String>) {
    let imports = shape
        .imports
        .iter()
        .filter(|import| {
            import.kind == InterfaceKind::Business && import.function_names().next().is_some()
        })
        .map(|import| {
            ComponentImport::new(import.name.clone(), !is_optional(manifest, &import.name))
        })
        .collect();
    let exports = shape
        .exports
        .iter()
        .filter(|export| {
            export.kind == InterfaceKind::Business || export.name.starts_with(SEARCH_SOURCE)
        })
        .map(|export| export.name.clone())
        .collect();
    (imports, exports)
}

fn migrations(
    manifest: &PluginManifest,
    admitted: &ComponentAdmission,
) -> Result<Vec<Migration>, StagingError> {
    let migrations: Vec<Migration> = admitted
        .migrations()
        .iter()
        .map(|migration| Migration {
            number: migration.number,
            name: migration.name.clone(),
            statements: migration.statements.clone(),
        })
        .collect();
    let listed = manifest
        .capabilities
        .scopes
        .iter()
        .any(|scope| scope == "acloud:platform/sql");
    if !migrations.is_empty() && !listed {
        return Err(StagingError::Refused(
            "migrations need acloud:platform/sql in the manifest".to_owned(),
        ));
    }
    check_migrations(&migrations).map_err(|error| StagingError::Refused(error.to_string()))?;
    Ok(migrations)
}

fn denied(reason: &str) -> StagingError {
    PluginError::CapabilityDenied(reason.to_owned()).into()
}
