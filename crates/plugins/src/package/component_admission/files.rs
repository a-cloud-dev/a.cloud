use std::collections::BTreeMap;

use crate::error::{PluginError, Result};
use crate::manifest::PluginManifest;

use super::assets::is_plain_path;

const TAKEN: [&str; 4] = ["assets", "migrations", "page", "tools"];
const MAX_FOLDER: usize = 40;
const MAX_FILES: usize = 1500;

pub(in crate::package) fn is_folder(name: &str) -> bool {
    (1..=MAX_FOLDER).contains(&name.len())
        && !TAKEN.contains(&name)
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

pub(super) fn take(
    manifest: &PluginManifest,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<Vec<(String, Vec<u8>)>> {
    let Some(folder) = &manifest.package_files else {
        return Ok(Vec::new());
    };
    if !is_folder(folder) {
        return Err(PluginError::InvalidManifest(format!(
            "package_files names one folder of a-z 0-9 _ - that is none of {}",
            TAKEN.join(", ")
        )));
    }
    let start = format!("{folder}/");
    let found: Vec<_> = files
        .extract_if(.., |path, _| path.starts_with(&start))
        .collect();
    if found.is_empty() {
        return Err(PluginError::InvalidPackage(format!(
            "package_files names `{folder}`, which has no files"
        )));
    }
    if found.len() > MAX_FILES {
        return Err(PluginError::InvalidPackage(format!(
            "`{folder}` has more than {MAX_FILES} files"
        )));
    }
    found
        .into_iter()
        .map(|(path, content)| {
            let inside = &path[start.len()..];
            if is_plain_path(inside) {
                Ok((inside.to_owned(), content))
            } else {
                Err(PluginError::InvalidPackage(format!(
                    "`{path}` has a name that cannot be read"
                )))
            }
        })
        .collect()
}
