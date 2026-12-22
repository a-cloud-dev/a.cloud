use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::artwork;
use crate::error::{PluginError, Result};
use crate::manifest::PluginManifest;
use crate::package::{
    build_acpkg, sanitize_entry_path, sha256_hex, sign_bytes, verify_component_package,
};
use crate::registry::RegistryPackageEntry;

#[derive(Clone, Debug)]
pub struct BuiltPackage {
    pub manifest: PluginManifest,
    pub bytes: Vec<u8>,
    pub sha256: String,
    pub signature: Option<String>,
    pub public_key: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignedRegistryIndex {
    pub version: u32,
    pub name: String,
    pub generated_at: i64,
    pub public_key_ed25519: String,
    pub packages: Vec<RegistryPackageEntry>,
    #[serde(default)]
    pub highlighted: Option<String>,
}

pub fn generate_keypair_hex() -> Result<(String, String)> {
    let mut secret = Zeroizing::new([0_u8; 32]);
    getrandom::fill(secret.as_mut()).map_err(|error| {
        PluginError::InvalidPackage(format!("could not generate signing key: {error}"))
    })?;
    let key = SigningKey::from_bytes(&secret);
    let priv_hex = hex::encode(&secret[..]);
    let pub_hex = hex::encode(key.verifying_key().to_bytes());
    Ok((priv_hex, pub_hex))
}

pub fn parse_signing_key(secret_hex: &str) -> Result<SigningKey> {
    let raw = hex::decode(secret_hex.trim())
        .map_err(|_| PluginError::InvalidPackage("invalid signing key hex".to_owned()))?;
    let bytes: [u8; 32] = raw
        .try_into()
        .map_err(|_| PluginError::InvalidPackage("signing key must be 32 bytes".to_owned()))?;
    Ok(SigningKey::from_bytes(&bytes))
}

pub fn pack_plugin_dir(dir: &Path, signing_key: Option<&SigningKey>) -> Result<BuiltPackage> {
    let manifest_raw = fs::read_to_string(dir.join("plugin.toml"))
        .map_err(|e| PluginError::InvalidManifest(format!("cannot read plugin.toml: {e}")))?;
    let manifest = PluginManifest::parse_component_toml(&manifest_raw)?;
    let entry = sanitize_entry_path(&manifest.entry)?;
    let component = fs::read(dir.join(&entry))
        .map_err(|e| PluginError::InvalidPackage(format!("read {entry}: {e}")))?;
    let mut assets = BTreeMap::from([(entry, component)]);
    let assets_dir = dir.join("assets");
    if assets_dir.is_dir() {
        collect_files(&assets_dir, &assets_dir, "assets", &mut assets)?;
    }
    let migrations_dir = dir.join("migrations");
    if migrations_dir.is_dir() {
        collect_files(&migrations_dir, &migrations_dir, "migrations", &mut assets)?;
    }
    let docs_dir = dir.join("docs");
    if docs_dir.is_dir() {
        collect_files(&docs_dir, &docs_dir, "docs", &mut assets)?;
    }
    let readme_path = dir.join("README.md");
    if readme_path.is_file() {
        let readme_bytes = fs::read(&readme_path)
            .map_err(|e| PluginError::InvalidPackage(format!("read README.md: {e}")))?;
        assets.insert("README.md".to_owned(), readme_bytes);
    }
    let asset_refs: Vec<(&str, &[u8])> = assets
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let bytes = build_acpkg(&manifest_raw, &asset_refs)?;
    let sha256 = sha256_hex(&bytes);
    let (signature, public_key) = match signing_key {
        Some(key) => (
            Some(sign_bytes(&bytes, key)),
            Some(hex::encode(key.verifying_key().to_bytes())),
        ),
        None => (None, None),
    };
    Ok(BuiltPackage {
        manifest,
        bytes,
        sha256,
        signature,
        public_key,
    })
}

pub fn build_signed_registry_index(
    name: &str,
    base_url: &str,
    package_files: &[PathBuf],
    signing_key: &SigningKey,
) -> Result<(SignedRegistryIndex, String, String)> {
    let clean_base = base_url.trim_end_matches('/');
    let mut packages = Vec::with_capacity(package_files.len());
    for file in package_files {
        let bytes = fs::read(file)
            .map_err(|e| PluginError::InvalidPackage(format!("read {}: {e}", file.display())))?;
        let sha256 = sha256_hex(&bytes);
        let signature_hex = sign_bytes(&bytes, signing_key);
        let public_key_hex = hex::encode(signing_key.verifying_key().to_bytes());
        let admitted = verify_component_package(&bytes, &sha256, &public_key_hex, &signature_hex)?;
        let manifest = admitted.manifest().clone();
        let filename = file
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| PluginError::InvalidPackage("invalid filename".to_owned()))?;
        let plugin_id = manifest.id.clone();
        let readme_url = manifest
            .readme
            .as_ref()
            .map(|_| format!("{clean_base}/{plugin_id}/README.md"));
        packages.push(RegistryPackageEntry {
            id: manifest.id,
            name: manifest.name,
            version: manifest.version,
            description: manifest.description,
            category: manifest.category,
            runtime: manifest.runtime,
            author: manifest.author,
            min_zone: manifest.network.default_min_zone,
            depends_on: manifest.network.depends_on,
            scopes: manifest.capabilities.scopes,
            http_hosts: manifest.capabilities.http,
            icon_url: None,
            artwork: artwork::from_files(&manifest.listing, admitted.files())?,
            listing: manifest.listing,
            video_url: None,
            readme_url,
            home_url: None,
            download_url: format!("{clean_base}/{filename}"),
            sha256,
            signature_ed25519: signature_hex,
        });
    }
    let index = SignedRegistryIndex {
        version: 1,
        name: name.to_owned(),
        generated_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| PluginError::InvalidPackage(error.to_string()))?
            .as_secs() as i64,
        public_key_ed25519: hex::encode(signing_key.verifying_key().to_bytes()),
        highlighted: None,
        packages,
    };
    let json = serde_json::to_string_pretty(&index)
        .map_err(|e| PluginError::InvalidPackage(e.to_string()))?;
    let sig = sign_bytes(json.as_bytes(), signing_key);
    Ok((index, json, sig))
}

fn collect_files(
    root: &Path,
    current: &Path,
    prefix: &str,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let entries = fs::read_dir(current)
        .map_err(|e| PluginError::InvalidPackage(format!("read dir {}: {e}", current.display())))?;
    for entry in entries {
        let entry = entry.map_err(|e| PluginError::InvalidPackage(e.to_string()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, prefix, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| PluginError::InvalidPackage(e.to_string()))?;
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            let full = format!("{prefix}/{rel_str}");
            let bytes = fs::read(&path).map_err(|e| {
                PluginError::InvalidPackage(format!("read {}: {e}", path.display()))
            })?;
            out.insert(full, bytes);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::verify_signature;

    #[test]
    fn a_folder_is_packed_signed_and_listed() -> std::result::Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempfile::tempdir()?;
        let plugin = dir.path().join("demo");
        fs::create_dir_all(plugin.join("assets"))?;
        fs::write(
            plugin.join("plugin.toml"),
            "id = 'demo'\nname = 'Demo'\nversion = '0.1.0'\nruntime = 'component'\nentry = 'component.wasm'\nicon = 'assets/icon.svg'\n",
        )?;
        fs::write(plugin.join("component.wasm"), b"\0asm\x0d\0\x01\0")?;
        fs::write(
            plugin.join("assets/icon.svg"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"/>",
        )?;
        let (private, public) = generate_keypair_hex()?;
        let key = parse_signing_key(&private)?;
        let built = pack_plugin_dir(&plugin, Some(&key))?;
        let package = dir.path().join("demo-0.1.0.acpkg");
        fs::write(&package, &built.bytes)?;
        let base = "https://plugins.a.cloud/packages";
        let (index, json, signature) =
            build_signed_registry_index("Official", base, &[package], &key)?;
        assert_eq!(index.packages.len(), 1);
        let listed: Vec<_> = index.packages[0]
            .artwork
            .iter()
            .map(|file| (file.path.as_str(), file.media_type.as_str()))
            .collect();
        assert_eq!(listed, [("assets/icon.svg", "image/svg+xml")]);
        verify_signature(json.as_bytes(), &public, &signature)?;
        Ok(())
    }
}
