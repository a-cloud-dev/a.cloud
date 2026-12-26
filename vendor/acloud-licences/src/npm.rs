use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::list::List;
use crate::{Kind, Package, Problem, Result};

const TYPES: &str = "@types/";

#[derive(Deserialize)]
struct Manifest {
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    license: Option<serde_json::Value>,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
    #[serde(default, rename = "optionalDependencies")]
    optional: BTreeMap<String, String>,
}

fn manifest(folder: &Path) -> Result<Manifest> {
    let path = folder.join("package.json");
    let problem = |error: String| Problem(format!("{}: {error}", path.display()));
    let text = std::fs::read(&path).map_err(|error| problem(error.to_string()))?;
    serde_json::from_slice(&text).map_err(|error| problem(error.to_string()))
}

fn licence(manifest: &Manifest) -> String {
    match &manifest.license {
        Some(serde_json::Value::String(name)) => name.clone(),
        Some(serde_json::Value::Object(old)) => old
            .get("type")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        _ => String::new(),
    }
}

fn resolve(from: &Path, name: &str) -> Option<PathBuf> {
    from.ancestors()
        .map(|folder| folder.join("node_modules").join(name))
        .find(|folder| folder.join("package.json").is_file())
        .and_then(|folder| folder.canonicalize().ok())
}

fn not_installed(name: &str, page: &Path) -> Problem {
    Problem(format!(
        "{name} is not installed in {}. Install what the page needs first",
        page.display()
    ))
}

fn described(folder: &Path, list: &List, missing: &mut Vec<String>) -> Result<(Package, Manifest)> {
    let read = manifest(folder)?;
    let bare = Package {
        name: read.name.clone(),
        version: read.version.clone(),
        kind: Kind::Npm,
        licence: licence(&read),
        source: format!(
            "https://www.npmjs.com/package/{}/v/{}",
            read.name, read.version
        ),
        texts: Vec::new(),
        open: None,
        held: None,
    };
    let package = list.complete(bare, folder)?;
    if package.texts.is_empty() && package.open.is_none() {
        missing.push(package.label());
    }
    Ok((package, read))
}

pub fn packages(
    page: &Path,
    tools: &[&str],
    list: &List,
    missing: &mut Vec<String>,
) -> Result<Vec<Package>> {
    let own = manifest(page)?;
    let start = page
        .canonicalize()
        .map_err(|error| Problem(format!("{}: {error}", page.display())))?;
    let mut waiting: Vec<(PathBuf, String, bool)> = own
        .dependencies
        .into_keys()
        .map(|name| (start.clone(), name, true))
        .collect();
    let mut found = BTreeMap::new();
    for tool in tools {
        let folder = tool
            .split('>')
            .try_fold(start.clone(), |from, name| resolve(&from, name))
            .ok_or_else(|| not_installed(tool, page))?;
        let (package, _) = described(&folder, list, missing)?;
        found.insert(folder, package);
    }
    while let Some((from, name, is_needed)) = waiting.pop() {
        if name.starts_with(TYPES) || list.is_left_out(Kind::Npm, &name) {
            continue;
        }
        let Some(folder) = resolve(&from, &name) else {
            if is_needed {
                return Err(not_installed(&name, page));
            }
            continue;
        };
        if found.contains_key(&folder) {
            continue;
        }
        let (package, read) = described(&folder, list, missing)?;
        let needed = read.dependencies.into_keys().map(|name| (name, true));
        let optional = read.optional.into_keys().map(|name| (name, false));
        waiting.extend(
            needed
                .chain(optional)
                .map(|(name, is_needed)| (folder.clone(), name, is_needed)),
        );
        found.insert(folder, package);
    }
    Ok(found.into_values().collect())
}
