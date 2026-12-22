use std::collections::BTreeMap;

use crate::error::{PluginError, Result};
use crate::manifest::PluginManifest;

use super::{checked_sha256, extract_files, manifest_text, sanitize_entry_path, verify_signature};

#[derive(Debug)]
pub struct ComponentAdmission {
    manifest: PluginManifest,
    sha256: String,
    component: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
}

impl ComponentAdmission {
    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    pub fn component(&self) -> &[u8] {
        &self.component
    }

    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }
}

pub fn verify_component_package(
    bytes: &[u8],
    expected_sha256: &str,
    trusted_public_key: &str,
    signature: &str,
) -> Result<ComponentAdmission> {
    let sha256 = checked_sha256(bytes, Some(expected_sha256))?;
    verify_signature(bytes, trusted_public_key, signature)?;
    let mut files = extract_files(bytes, true)?;
    let manifest = PluginManifest::parse_component_toml(manifest_text(&files)?)?;
    manifest.require_installable()?;
    if sanitize_entry_path(&manifest.entry)? != manifest.entry || manifest.entry == "manifest.toml"
    {
        return Err(PluginError::InvalidManifest(
            "component entry must be an unambiguous archive path".to_owned(),
        ));
    }
    let component = files.remove(&manifest.entry).ok_or_else(|| {
        PluginError::InvalidPackage(format!("missing component entry `{}`", manifest.entry))
    })?;
    if !wasmparser::Parser::is_component(&component) {
        return Err(PluginError::InvalidPackage(
            "entry is not a WebAssembly component".to_owned(),
        ));
    }
    wasmparser::Validator::new()
        .validate_all(&component)
        .map_err(|error| PluginError::InvalidPackage(format!("invalid component: {error}")))?;
    Ok(ComponentAdmission {
        manifest,
        sha256,
        component,
        files,
    })
}
