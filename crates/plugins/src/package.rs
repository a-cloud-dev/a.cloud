use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

use crate::error::{PluginError, Result};

const MAX_PACKAGE_COMPRESSED: usize = 16 * 1024 * 1024;
const MAX_PACKAGE_DECOMPRESSED: u64 = 48 * 1024 * 1024;
const MAX_ENTRIES: usize = 256;

mod component_admission;
pub use component_admission::{
    ComponentAdmission, NavEntry, PackageMigration, PackagePage, PageManifest, SurfaceSpec,
    asset_media_type, verify_component_package,
};

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn sign_bytes(bytes: &[u8], signing_key: &SigningKey) -> String {
    let sig = signing_key.sign(bytes);
    hex::encode(sig.to_bytes())
}

#[derive(Clone, Copy, Debug)]
pub struct PackageSignature<'a> {
    pub public_key_hex: &'a str,
    pub signature_hex: &'a str,
}

pub fn require_public_key(public_key_hex: &str) -> Result<()> {
    parse_public_key(public_key_hex).map(|_| ())
}

fn parse_public_key(public_key_hex: &str) -> Result<VerifyingKey> {
    let key_bytes = hex::decode(public_key_hex.trim())
        .map_err(|_| PluginError::InvalidSignature("public key is not valid hex".to_owned()))?;
    let key_arr: [u8; 32] = key_bytes
        .try_into()
        .map_err(|_| PluginError::InvalidSignature("public key must be 32 bytes".to_owned()))?;
    VerifyingKey::from_bytes(&key_arr)
        .map_err(|_| PluginError::InvalidSignature("malformed Ed25519 public key".to_owned()))
}

pub fn verify_signature(bytes: &[u8], public_key_hex: &str, signature_hex: &str) -> Result<()> {
    let verifying_key = parse_public_key(public_key_hex)?;
    let sig_bytes = hex::decode(signature_hex.trim())
        .map_err(|_| PluginError::InvalidSignature("signature is not valid hex".to_owned()))?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| PluginError::InvalidSignature("signature must be 64 bytes".to_owned()))?;
    let signature = Signature::from_bytes(&sig_arr);
    verifying_key.verify_strict(bytes, &signature).map_err(|_| {
        PluginError::InvalidSignature("Ed25519 signature verification failed".to_owned())
    })
}

pub fn build_acpkg(manifest_toml: &str, files: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    let mut tar_buf = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_buf);
        append_tar_entry(&mut builder, "manifest.toml", manifest_toml.as_bytes())?;
        for (path, content) in files {
            let clean = sanitize_entry_path(path)?;
            append_tar_entry(&mut builder, &clean, content)?;
        }
        builder
            .finish()
            .map_err(|error| PluginError::InvalidPackage(error.to_string()))?;
    }
    zstd::encode_all(Cursor::new(tar_buf), 3)
        .map_err(|error| PluginError::InvalidPackage(error.to_string()))
}

fn append_tar_entry(
    builder: &mut tar::Builder<&mut Vec<u8>>,
    path: &str,
    bytes: &[u8],
) -> Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    builder
        .append_data(&mut header, path, bytes)
        .map_err(|error| PluginError::InvalidPackage(error.to_string()))
}

fn checked_sha256(bytes: &[u8], expected_sha256: Option<&str>) -> Result<String> {
    if bytes.is_empty() || bytes.len() > MAX_PACKAGE_COMPRESSED {
        return Err(PluginError::InvalidPackage(
            "package size out of bounds".to_owned(),
        ));
    }
    let actual_sha256 = sha256_hex(bytes);
    if let Some(expected) = expected_sha256
        && !actual_sha256.eq_ignore_ascii_case(expected.trim())
    {
        return Err(PluginError::InvalidSignature(
            "SHA-256 checksum mismatch".to_owned(),
        ));
    }
    Ok(actual_sha256)
}

fn extract_files(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
    let decoder = zstd::Decoder::new(Cursor::new(bytes))
        .map_err(|error| PluginError::InvalidPackage(format!("zstd decode failed: {error}")))?;
    let mut limited = decoder.take(MAX_PACKAGE_DECOMPRESSED + 1);
    let mut tar_bytes = Vec::new();
    limited
        .read_to_end(&mut tar_bytes)
        .map_err(|error| PluginError::InvalidPackage(format!("decompression failed: {error}")))?;
    if tar_bytes.len() as u64 > MAX_PACKAGE_DECOMPRESSED {
        return Err(PluginError::InvalidPackage(
            "decompressed package exceeds 32 MiB limit".to_owned(),
        ));
    }
    let mut archive = tar::Archive::new(Cursor::new(tar_bytes));
    let mut files = BTreeMap::new();
    let entries = archive
        .entries()
        .map_err(|error| PluginError::InvalidPackage(error.to_string()))?;
    for (count, entry_res) in entries.enumerate() {
        if count >= MAX_ENTRIES {
            return Err(PluginError::InvalidPackage(
                "package contains too many files".to_owned(),
            ));
        }
        let mut entry =
            entry_res.map_err(|error| PluginError::InvalidPackage(error.to_string()))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path_str = entry
            .path()
            .map_err(|error| PluginError::InvalidPackage(error.to_string()))?
            .to_string_lossy()
            .into_owned();
        let clean = sanitize_entry_path(&path_str)?;
        let mut content = Vec::new();
        entry
            .read_to_end(&mut content)
            .map_err(|error| PluginError::InvalidPackage(error.to_string()))?;
        if files.insert(clean, content).is_some() {
            return Err(PluginError::InvalidPackage(
                "duplicate archive entry".to_owned(),
            ));
        }
    }
    Ok(files)
}

fn manifest_text(files: &BTreeMap<String, Vec<u8>>) -> Result<&str> {
    let manifest = files
        .get("manifest.toml")
        .ok_or_else(|| PluginError::InvalidPackage("missing manifest.toml".to_owned()))?;
    std::str::from_utf8(manifest)
        .map_err(|_| PluginError::InvalidManifest("manifest.toml must be UTF-8".to_owned()))
}

pub fn sanitize_entry_path(raw: &str) -> Result<String> {
    let trimmed = raw.trim_start_matches("./");
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.contains('\\')
        || trimmed
            .split('/')
            .any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return Err(PluginError::InvalidPackage(format!(
            "unsafe archive path `{raw}`"
        )));
    }
    Ok(trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verify(bytes: &[u8], key: &str, signature: &str) -> Result<()> {
        checked_sha256(bytes, None)?;
        verify_signature(bytes, key, signature)
    }

    #[test]
    fn a_signature_holds_only_for_its_bytes_and_key() -> Result<()> {
        let signing = SigningKey::from_bytes(&[7_u8; 32]);
        let key = hex::encode(signing.verifying_key().to_bytes());
        let bytes = build_acpkg("id = 'demo'", &[])?;
        let signature = sign_bytes(&bytes, &signing);
        verify(&bytes, &key, &signature)?;
        let other = SigningKey::from_bytes(&[8_u8; 32]);
        let other_key = hex::encode(other.verifying_key().to_bytes());
        let mut tampered = bytes.clone();
        if let Some(last) = tampered.last_mut() {
            *last ^= 0xff;
        }
        for (bytes, key, signature) in [
            (&tampered, key.as_str(), signature.as_str()),
            (&bytes, key.as_str(), ""),
            (&bytes, key.as_str(), sign_bytes(&bytes, &other).as_str()),
            (&bytes, other_key.as_str(), signature.as_str()),
            (&bytes, "", signature.as_str()),
        ] {
            assert!(matches!(
                verify(bytes, key, signature),
                Err(PluginError::InvalidSignature(_))
            ));
        }
        Ok(())
    }
}
