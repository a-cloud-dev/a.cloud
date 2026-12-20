use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};

use crate::error::{PluginError, Result};
use crate::manifest::{PluginManifest, valid_plugin_id};
use crate::package::{build_acpkg, sha256_hex, sign_bytes, verify_and_extract};
use crate::registry::RegistryPackageEntry;
use crate::showcase::{RegistryMedia, preview_mime};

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
}

pub fn generate_keypair_hex() -> (String, String) {
    let key = SigningKey::generate(&mut rand_core::OsRng);
    let priv_hex = hex::encode(key.to_bytes());
    let pub_hex = hex::encode(key.verifying_key().to_bytes());
    (priv_hex, pub_hex)
}

pub fn parse_signing_key(secret_hex: &str) -> Result<SigningKey> {
    let raw = hex::decode(secret_hex.trim())
        .map_err(|_| PluginError::InvalidPackage("invalid signing key hex".to_owned()))?;
    let bytes: [u8; 32] = raw
        .try_into()
        .map_err(|_| PluginError::InvalidPackage("signing key must be 32 bytes".to_owned()))?;
    Ok(SigningKey::from_bytes(&bytes))
}

pub fn init_plugin_dir(dir: &Path, id: &str, name: &str, min_zone: &str) -> Result<()> {
    if !valid_plugin_id(id) {
        return Err(PluginError::InvalidManifest(format!(
            "invalid plugin id `{id}`"
        )));
    }
    let assets_dir = dir.join("assets");
    fs::create_dir_all(&assets_dir).map_err(|e| PluginError::InvalidPackage(e.to_string()))?;
    let manifest = format!(
        "id = \"{id}\"\n\
         name = \"{name}\"\n\
         version = \"0.1.0\"\n\
         description = \"{name} plugin for a.cloud\"\n\
         author = \"a.cloud\"\n\
         category = \"productivity\"\n\
         runtime = \"wasm\"\n\
         entry = \"plugin.wasm\"\n\
         icon = \"assets/icon.svg\"\n\n\
         [network]\n\
         default_min_zone = \"{min_zone}\"\n\n\
         [capabilities]\n\
         scopes = [\"ai:tools\"]\n\n\
         [[contributes.slots]]\n\
         id = \"main\"\n\
         target = \"app.main\"\n\
         mode = \"declarative\"\n\
         entry = \"render\"\n\
         title = \"{name}\"\n"
    );
    let wat_src = "(module\n  \
        (memory (export \"memory\") 1)\n  \
        (global $bump (mut i32) (i32.const 1024))\n  \
        (data (i32.const 64) \"{\\\"ok\\\":true,\\\"ui\\\":[{\\\"kind\\\":\\\"text\\\",\\\"text\\\":\\\"Ready\\\"}]}\")\n  \
        (func (export \"acloud_health\") (result i32) (i32.const 1))\n  \
        (func (export \"acloud_alloc\") (param $n i32) (result i32)\n    \
            (local $p i32)\n    \
            (local.set $p (global.get $bump))\n    \
            (global.set $bump (i32.add (local.get $p) (local.get $n)))\n    \
            (local.get $p))\n  \
        (func (export \"acloud_call\") (param i32 i32 i32 i32) (result i64)\n    \
            (i64.or (i64.shl (i64.const 64) (i64.const 32)) (i64.const 51)))\n\
    )\n";
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"><rect x=\"3\" y=\"3\" width=\"18\" height=\"18\" rx=\"4\"/></svg>\n";
    write_file(&dir.join("plugin.toml"), manifest.as_bytes())?;
    write_file(&dir.join("plugin.wat"), wat_src.as_bytes())?;
    write_file(&assets_dir.join("icon.svg"), svg.as_bytes())?;
    Ok(())
}

pub fn pack_plugin_dir(dir: &Path, signing_key: Option<&SigningKey>) -> Result<BuiltPackage> {
    let manifest_raw = fs::read_to_string(dir.join("plugin.toml"))
        .map_err(|e| PluginError::InvalidManifest(format!("cannot read plugin.toml: {e}")))?;
    let manifest = PluginManifest::parse_toml(&manifest_raw)?;
    let wasm = load_wasm(dir)?;
    let mut assets = BTreeMap::new();
    let assets_dir = dir.join("assets");
    if assets_dir.is_dir() {
        collect_files(&assets_dir, &assets_dir, "assets", &mut assets)?;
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
    let bytes = build_acpkg(&manifest_raw, wasm.as_deref(), &asset_refs)?;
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
        let extracted = verify_and_extract(&bytes, None, None)?;
        let filename = file
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| PluginError::InvalidPackage("invalid filename".to_owned()))?;
        let has_app_main = extracted
            .manifest
            .contributes
            .slots
            .iter()
            .any(|slot| slot.target == "app.main");
        let plugin_id = extracted.manifest.id.clone();
        let readme_url = extracted
            .manifest
            .readme
            .as_ref()
            .map(|_| format!("{clean_base}/{plugin_id}/README.md"));
        let asset = |path: &str, kind: &str| {
            preview_mime(path).is_some_and(|mime| mime.starts_with(kind))
                && extracted.files.contains_key(path)
        };
        let media = RegistryMedia {
            icon: extracted
                .manifest
                .icon
                .clone()
                .filter(|path| asset(path, "image/")),
            screenshots: extracted
                .manifest
                .screenshots
                .iter()
                .filter(|path| asset(path, "image/"))
                .take(10)
                .cloned()
                .collect(),
            video: extracted
                .manifest
                .video
                .clone()
                .filter(|path| asset(path, "video/")),
        };
        let media =
            (media.icon.is_some() || !media.screenshots.is_empty() || media.video.is_some())
                .then_some(media);
        packages.push(RegistryPackageEntry {
            id: extracted.manifest.id,
            name: extracted.manifest.name,
            version: extracted.manifest.version,
            description: extracted.manifest.description,
            descriptions: extracted.manifest.descriptions,
            changelog: extracted.manifest.changelog,
            media,
            category: extracted.manifest.category,
            runtime: extracted.manifest.runtime,
            author: extracted.manifest.author,
            min_zone: extracted.manifest.network.default_min_zone,
            depends_on: extracted.manifest.network.depends_on,
            scopes: extracted.manifest.capabilities.scopes,
            http_hosts: extracted.manifest.capabilities.http,
            icon_url: None,
            screenshots: Vec::new(),
            video_url: None,
            readme_url,
            home_url: has_app_main.then(|| format!("/apps/{plugin_id}")),
            download_url: format!("{clean_base}/{filename}"),
            sha256: extracted.sha256,
            signature_ed25519: sign_bytes(&bytes, signing_key),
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
        packages,
    };
    let json = serde_json::to_string_pretty(&index)
        .map_err(|e| PluginError::InvalidPackage(e.to_string()))?;
    let sig = sign_bytes(json.as_bytes(), signing_key);
    Ok((index, json, sig))
}

fn load_wasm(dir: &Path) -> Result<Option<Vec<u8>>> {
    let wasm_path = dir.join("plugin.wasm");
    if wasm_path.is_file() {
        let bytes = fs::read(&wasm_path)
            .map_err(|e| PluginError::InvalidPackage(format!("read plugin.wasm: {e}")))?;
        return Ok(Some(bytes));
    }
    let wat_path = dir.join("plugin.wat");
    if wat_path.is_file() {
        let src = fs::read_to_string(&wat_path)
            .map_err(|e| PluginError::InvalidPackage(format!("read plugin.wat: {e}")))?;
        let bytes = wat::parse_str(&src)
            .map_err(|e| PluginError::InvalidPackage(format!("compile plugin.wat: {e}")))?;
        return Ok(Some(bytes));
    }
    Ok(None)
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

fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).map_err(|e| PluginError::InvalidPackage(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::verify_signature;

    #[test]
    #[expect(clippy::expect_used)]
    fn publishes_localized_showcase_from_signed_package() {
        let dir = tempfile::tempdir().expect("package directory");
        let file = dir.path().join("visual-2.0.0.acpkg");
        let manifest = r#"
id = "visual"
name = "Visual"
version = "2.0.0"
description = "Fallback"
icon = "assets/visual.svg"
screenshots = ["docs/board.webp", "docs/absent.webp"]
video = "docs/demo.mp4"

[descriptions]
en = "Browse the board"
de = "Das Board ansehen"

[[changelog]]
version = "2.0.0"
date = "2024-02-29"

[changelog.entries]
en = ["New board"]
de = ["Neues Board"]
"#;
        let bytes = build_acpkg(
            manifest,
            Some(b"\0asm\x01\0\0\0"),
            &[
                ("assets/visual.svg", b"<svg/>"),
                ("docs/board.webp", b"picture"),
                ("docs/demo.mp4", b"video"),
            ],
        )
        .expect("package");
        fs::write(&file, &bytes).expect("save package");
        let key = SigningKey::from_bytes(&[13_u8; 32]);
        let (index, json, signature) =
            build_signed_registry_index("Test", "https://example.test/packages", &[file], &key)
                .expect("index");
        verify_signature(json.as_bytes(), &index.public_key_ed25519, &signature)
            .expect("index signature");
        let entry = &index.packages[0];
        let media = entry.media.as_ref().expect("preview references");
        assert_eq!(media.path("logo"), Some("assets/visual.svg"));
        assert_eq!(media.path("screenshot-0"), Some("docs/board.webp"));
        assert_eq!(media.path("screenshot-1"), None);
        assert_eq!(media.path("video"), Some("docs/demo.mp4"));
        assert_eq!(entry.descriptions["de"], "Das Board ansehen");
        assert_eq!(entry.changelog[0].entries["de"], ["Neues Board"]);
        verify_and_extract(
            &bytes,
            Some(&entry.sha256),
            Some((&index.public_key_ed25519, &entry.signature_ed25519)),
        )
        .expect("package signature");
    }

    #[test]
    fn scaffolds_packs_signs_and_builds_registry_index() {
        let tmp = tempfile::tempdir().ok();
        assert!(tmp.is_some());
        if let Some(dir) = tmp {
            let plugin_dir = dir.path().join("demo");
            assert!(init_plugin_dir(&plugin_dir, "demo-sdk", "Demo SDK", "vpn").is_ok());
            let (priv_hex, pub_hex) = generate_keypair_hex();
            let key = parse_signing_key(&priv_hex);
            assert!(key.is_ok());
            if let Ok(signing_key) = key {
                let built = pack_plugin_dir(&plugin_dir, Some(&signing_key));
                assert!(built.is_ok());
                if let Ok(pkg) = built {
                    assert_eq!(pkg.manifest.id, "demo-sdk");
                    assert!(pkg.signature.is_some());
                    let pkg_path = dir.path().join("demo-sdk-0.1.0.acpkg");
                    assert!(fs::write(&pkg_path, &pkg.bytes).is_ok());
                    let built_idx = build_signed_registry_index(
                        "Official",
                        "https://plugins.a.cloud/packages",
                        &[pkg_path],
                        &signing_key,
                    );
                    assert!(built_idx.is_ok());
                    if let Ok((index, json, sig)) = built_idx {
                        assert_eq!(index.packages.len(), 1);
                        assert!(verify_signature(json.as_bytes(), &pub_hex, &sig).is_ok());
                    }
                }
            }
        }
    }
}
