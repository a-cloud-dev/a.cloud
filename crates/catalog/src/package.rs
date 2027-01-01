use acloud_apps::{Author, ComponentImport, ComponentPage, PackageFile};
use acloud_plugins::artwork::{self, Artwork};
use acloud_plugins::package::verify_component_package;
use acloud_plugins::{PluginError, PluginManifest, RegistryPackageEntry};
use acloud_store::Migration;
use bytes::Bytes;

use super::admission::{PackageError, interfaces, migrations};
use super::choice::Offered;
use super::examined::Signed;
use super::page::{StoredPage, stored_page};
use super::token::client_for;
use super::{At, HostSide};

pub const LICENCES: &str = "THIRD-PARTY-LICENCES.txt";

pub(crate) type Interfaces = Result<(Vec<ComponentImport>, Vec<String>), String>;

pub struct Component {
    pub code: Bytes,
    pub digest: String,
    pub authority: String,
    pub author: Option<Author>,
    pub interfaces: Interfaces,
    pub migrations: Vec<Migration>,
    pub(crate) artwork: Vec<(Artwork, Bytes)>,
    pub page: Option<ComponentPage>,
    pub page_files: Vec<Bytes>,
    pub package_files: Vec<(PackageFile, Bytes)>,
}

pub struct Package {
    pub manifest: PluginManifest,
    pub component: Component,
}

pub async fn fetch(
    at: &At<'_>,
    Offered {
        registry,
        entry,
        key_changes,
    }: &Offered,
) -> Result<Package, PackageError> {
    let client = client_for(at, (&registry.id, &registry.url)).await?;
    let bytes = client
        .download_package(&registry.url, &entry.download_url)
        .await?;
    let key = registry.public_key_ed25519.trim().to_ascii_lowercase();
    let mut package = admit(at.host, bytes, entry, key).await?;
    if let Some(author) = &mut package.component.author {
        author.changes.clone_from(key_changes);
    }
    let found = (
        package.manifest.id.as_str(),
        package.manifest.version.as_str(),
    );
    if found != (entry.id.as_str(), entry.version.as_str()) {
        return Err(differs("the package is not the one the index names"));
    }
    Ok(package)
}

struct Opened {
    manifest: PluginManifest,
    code: Bytes,
    digest: String,
    migrations: Vec<Migration>,
    artwork: Vec<(Artwork, Bytes)>,
    page: Option<StoredPage>,
    package_files: Vec<(PackageFile, Bytes)>,
}

fn package_file((path, content): (String, Vec<u8>)) -> (PackageFile, Bytes) {
    let file = PackageFile {
        path,
        size: i64::try_from(content.len()).unwrap_or(i64::MAX),
        blob_hash: blake3::hash(&content).to_hex().to_string(),
    };
    (file, content.into())
}

fn opened(
    bytes: &[u8],
    entry: &RegistryPackageEntry,
    (authority, page_head): (&str, &str),
) -> Result<Opened, PackageError> {
    let mut admitted =
        verify_component_package(bytes, &entry.sha256, authority, &entry.signature_ed25519)?;
    if let Some(author) = &entry.author_signature {
        author.verify(bytes)?;
    }
    let manifest = admitted.manifest().clone();
    let mut artwork = artwork_of(&manifest, |path| admitted.files().get(path).cloned())?;
    require_listing(entry, &manifest, &artwork)?;
    artwork.extend(admitted.files().get(LICENCES).map(|text| licences(text)));
    Ok(Opened {
        code: Bytes::copy_from_slice(admitted.component()),
        digest: admitted.sha256().to_owned(),
        migrations: migrations(&manifest, &admitted)?,
        artwork,
        page: admitted
            .page()
            .map(|page| stored_page(page, admitted.files(), page_head))
            .transpose()?,
        package_files: admitted
            .take_package_files()
            .into_iter()
            .map(package_file)
            .collect(),
        manifest,
    })
}

pub async fn admit(
    host: &HostSide,
    bytes: Vec<u8>,
    entry: &RegistryPackageEntry,
    authority: String,
) -> Result<Package, PackageError> {
    let (listed, key, head) = (entry.clone(), authority.clone(), host.page_head);
    let opened = tokio::task::spawn_blocking(move || opened(&bytes, &listed, (&key, head)))
        .await
        .map_err(|_| PackageError::Refused("package inspection stopped".to_owned()))??;
    let package = Signed {
        digest: opened.digest.clone(),
        authority: authority.clone(),
    };
    let interfaces = interfaces(host, package, (&opened.code, &opened.manifest))
        .await
        .map_err(|error| error.to_string());
    let (page, page_files) = opened
        .page
        .map(|stored| (stored.page, stored.files))
        .unzip();
    Ok(Package {
        component: Component {
            code: opened.code,
            digest: opened.digest,
            authority,
            author: entry.author_signature.as_ref().map(|author| Author {
                key: author.key.clone(),
                changes: Vec::new(),
            }),
            interfaces,
            migrations: opened.migrations,
            artwork: opened.artwork,
            page,
            page_files: page_files.unwrap_or_default(),
            package_files: opened.package_files,
        },
        manifest: opened.manifest,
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

fn licences(text: &[u8]) -> (Artwork, Bytes) {
    let file = Artwork {
        path: LICENCES.to_owned(),
        sha256: acloud_plugins::sha256_hex(text),
        size: text.len() as u64,
        media_type: "text/plain; charset=utf-8".to_owned(),
    };
    (file, Bytes::copy_from_slice(text))
}

fn require_listing(
    entry: &RegistryPackageEntry,
    manifest: &PluginManifest,
    files: &[(Artwork, Bytes)],
) -> Result<(), PackageError> {
    let is_same_art = files.len() == entry.artwork.len()
        && files.iter().all(|(file, _)| entry.artwork.contains(file));
    if manifest.listing == entry.listing && is_same_art {
        Ok(())
    } else {
        Err(differs("the package listing differs from the signed index"))
    }
}

fn differs(reason: &str) -> PackageError {
    PluginError::InvalidPackage(reason.to_owned()).into()
}

#[cfg(test)]
mod tests {
    use std::future::{Future, poll_fn};
    use std::task::Poll;

    use super::*;

    const LARGE: usize = 16 * 1024 * 1024;

    #[tokio::test]
    async fn a_large_package_is_checked_beside_the_requests() {
        let entry: RegistryPackageEntry = serde_json::from_value(serde_json::json!({
            "id": "notes",
            "name": "Notes",
            "version": "1.0.0",
            "downloadUrl": "",
            "sha256": "",
            "signatureEd25519": "",
        }))
        .expect("an entry");
        let host = HostSide::default();
        let mut admitting = std::pin::pin!(admit(&host, vec![0; LARGE], &entry, String::new()));

        let first = poll_fn(|context| Poll::Ready(admitting.as_mut().poll(context))).await;

        assert!(first.is_pending());
        assert!(admitting.await.is_err());
    }
}
