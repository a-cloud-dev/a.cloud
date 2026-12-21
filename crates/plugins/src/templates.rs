use std::collections::{BTreeMap, HashSet};

use crate::{PluginError, PluginManifest, Result, valid_plugin_id};

fn segment(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 250
        && name.trim() == name
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
}

fn invalid() -> PluginError {
    PluginError::InvalidManifest("Invalid editor project template or missing entry file".into())
}

pub fn validate(manifest: &PluginManifest, files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    let mut ids = HashSet::new();
    for editor in &manifest.contributes.editors {
        if editor.templates.is_empty() {
            continue;
        }
        if !valid_plugin_id(&editor.id)
            || !ids.insert(&editor.id)
            || editor.templates.len() > 32
            || !editor.capabilities.iter().any(|c| c == "edit")
            || !manifest
                .capabilities
                .scopes
                .iter()
                .any(|s| s == "files:write")
            || !files.contains_key(&editor.entry)
        {
            return Err(invalid());
        }
        let mut names = HashSet::new();
        for spec in &editor.templates {
            if !valid_plugin_id(&spec.id)
                || !names.insert(&spec.id)
                || !segment(&spec.folder)
                || spec.label.trim().is_empty()
                || spec.label.len() > 100
                || !editor
                    .extensions
                    .iter()
                    .any(|ext| ext.starts_with('.') && spec.main.ends_with(ext))
            {
                return Err(invalid());
            }
            validate_files(files, &editor.id, spec)?;
        }
    }
    Ok(())
}

fn validate_files(
    files: &BTreeMap<String, Vec<u8>>,
    editor: &str,
    spec: &crate::manifest::ProjectTemplate,
) -> Result<()> {
    let prefix = format!("assets/templates/{}/{}/", editor, spec.id);
    let mut size = 0;
    let mut paths = HashSet::new();
    for (file, bytes) in files {
        let Some(path) = file.strip_prefix(&prefix) else {
            continue;
        };
        size += bytes.len();
        if path.len() > 1000
            || path.split('/').count() > 12
            || !path.split('/').all(segment)
            || bytes.len() > 1_048_576
            || size > 8_388_608
            || std::str::from_utf8(bytes).is_err()
            || paths.len() >= 128
            || !paths.insert(path.to_lowercase())
        {
            return Err(invalid());
        }
    }
    if !files.contains_key(&format!("{prefix}{}", spec.main))
        || paths
            .iter()
            .any(|p| p.match_indices('/').any(|(i, _)| paths.contains(&p[..i])))
    {
        return Err(invalid());
    }
    Ok(())
}
