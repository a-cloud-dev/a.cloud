use acloud_core::capabilities::sql::Migration;
use acloud_core::plugins::{ComponentImport, PluginRegistry};
use acloud_plugins::artwork::{self, Artwork};
use acloud_plugins::package::verify_component_package;
use acloud_plugins::{
    PackageSignature, PluginError, PluginManager, PluginManifest, RegistryPackageEntry,
    verify_and_extract,
};
use bytes::Bytes;

use crate::services::component_packages::{StagingError, interfaces, migrations};

pub(crate) type Interfaces = Result<(Vec<ComponentImport>, Vec<String>), String>;

pub(crate) struct Component {
    pub(crate) code: Bytes,
    pub(crate) digest: String,
    pub(crate) authority: String,
    pub(crate) interfaces: Interfaces,
    pub(crate) migrations: Vec<Migration>,
    pub(crate) artwork: Vec<(Artwork, Bytes)>,
}

pub(crate) struct Package {
    pub(crate) manifest: PluginManifest,
    pub(crate) bytes: Vec<u8>,
    pub(crate) component: Option<Component>,
}

pub(crate) async fn fetch(
    manager: &PluginManager,
    registry: &PluginRegistry,
    entry: &RegistryPackageEntry,
) -> Result<Package, StagingError> {
    let bytes = manager
        .registry()
        .download_package(&entry.download_url)
        .await?;
    let key = registry.public_key_ed25519.trim().to_ascii_lowercase();
    let package = if entry.runtime == "component" {
        component(bytes, entry, key).await?
    } else {
        let signature = PackageSignature {
            public_key_hex: &key,
            signature_hex: &entry.signature_ed25519,
        };
        let extracted = verify_and_extract(&bytes, Some(&entry.sha256), signature)?;
        if !entry.artwork.is_empty() {
            require_listing(
                entry,
                &extracted.manifest,
                &artwork_of(&extracted.manifest, |path| {
                    extracted.files.get(path).cloned()
                })?,
            )?;
        }
        Package {
            manifest: extracted.manifest,
            bytes,
            component: None,
        }
    };
    let found = (
        package.manifest.id.as_str(),
        package.manifest.version.as_str(),
    );
    if found != (entry.id.as_str(), entry.version.as_str()) {
        return Err(differs("the package is not the one the index names"));
    }
    Ok(package)
}

async fn component(
    bytes: Vec<u8>,
    entry: &RegistryPackageEntry,
    authority: String,
) -> Result<Package, StagingError> {
    let admitted =
        verify_component_package(&bytes, &entry.sha256, &authority, &entry.signature_ed25519)?;
    let manifest = admitted.manifest().clone();
    let artwork = artwork_of(&manifest, |path| admitted.files().get(path).cloned())?;
    require_listing(entry, &manifest, &artwork)?;
    let migrations = migrations(&manifest, &admitted)?;
    let interfaces = interfaces(admitted.component(), &manifest)
        .await
        .map_err(|error| error.to_string());
    Ok(Package {
        component: Some(Component {
            code: Bytes::copy_from_slice(admitted.component()),
            digest: admitted.sha256().to_owned(),
            authority,
            interfaces,
            migrations,
            artwork,
        }),
        manifest,
        bytes,
    })
}

fn artwork_of(
    manifest: &PluginManifest,
    file: impl Fn(&str) -> Option<Vec<u8>>,
) -> Result<Vec<(Artwork, Bytes)>, PluginError> {
    artwork::declared(&manifest.listing)
        .into_iter()
        .map(|(role, path)| {
            let bytes = file(path).ok_or_else(|| {
                PluginError::InvalidPackage(format!("{path} is missing in the package"))
            })?;
            Ok((artwork::describe(role, path, &bytes)?, Bytes::from(bytes)))
        })
        .collect()
}

fn require_listing(
    entry: &RegistryPackageEntry,
    manifest: &PluginManifest,
    files: &[(Artwork, Bytes)],
) -> Result<(), StagingError> {
    let is_same_art = files.len() == entry.artwork.len()
        && files.iter().all(|(file, _)| entry.artwork.contains(file));
    if manifest.listing == entry.listing && is_same_art {
        Ok(())
    } else {
        Err(differs("the package listing differs from the signed index"))
    }
}

fn differs(reason: &str) -> StagingError {
    PluginError::InvalidPackage(reason.to_owned()).into()
}
