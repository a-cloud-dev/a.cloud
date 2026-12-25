use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::list::List;
use crate::{Kind, Package, Problem, Program, Result, texts};

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Crate>,
    workspace_members: BTreeSet<String>,
}

#[derive(Deserialize)]
struct Crate {
    id: String,
    name: String,
    version: String,
    license: Option<String>,
    repository: Option<String>,
    source: Option<String>,
    manifest_path: PathBuf,
}

#[derive(Deserialize)]
struct Origin {
    git: Commit,
}

#[derive(Deserialize)]
struct Commit {
    sha1: String,
}

const VENDORED: &str = "vendor";

type Named = (String, String);

fn cargo(root: &Path, arguments: &[&str]) -> Result<String> {
    let output = Command::new("cargo")
        .args(arguments)
        .arg("--locked")
        .current_dir(root)
        .output()
        .map_err(|error| Problem(format!("cargo could not be run: {error}")))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Err(Problem(format!(
        "cargo {}: {}",
        arguments.first().unwrap_or(&""),
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

fn named(line: &str) -> Option<Named> {
    let mut words = line.split_whitespace();
    let name = words.next()?;
    let version = words.next()?.strip_prefix('v')?;
    Some((name.to_owned(), version.to_owned()))
}

fn shipped(root: &Path, program: &Program<'_>, target: &str) -> Result<BTreeSet<Named>> {
    let mut arguments = vec![
        "tree",
        "--edges",
        "normal,no-proc-macro",
        "--prefix",
        "none",
        "--format",
        "{p}",
        "--target",
        target,
    ];
    arguments.extend_from_slice(program.arguments);
    Ok(cargo(root, &arguments)?.lines().filter_map(named).collect())
}

fn known(root: &Path, target: &str) -> Result<Metadata> {
    let arguments = [
        "metadata",
        "--format-version",
        "1",
        "--all-features",
        "--filter-platform",
        target,
    ];
    serde_json::from_str(&cargo(root, &arguments)?)
        .map_err(|error| Problem(format!("cargo metadata: {error}")))
}

impl Crate {
    fn folder(&self) -> &Path {
        self.manifest_path.parent().unwrap_or(Path::new("."))
    }

    fn is_from_registry(&self) -> bool {
        self.source
            .as_deref()
            .is_some_and(|source| source.starts_with("registry+"))
    }

    fn commit(&self) -> Option<String> {
        let text = std::fs::read(self.folder().join(".cargo_vcs_info.json")).ok()?;
        let origin: Origin = serde_json::from_slice(&text).ok()?;
        Some(origin.git.sha1)
    }

    fn address(&self) -> String {
        let repository = self.repository.clone().unwrap_or_default();
        match self.source.as_deref() {
            Some(_) if self.is_from_registry() => {
                format!("https://crates.io/crates/{}/{}", self.name, self.version)
            }
            Some(source) => source.trim_start_matches("git+").to_owned(),
            None => repository,
        }
    }
}

fn is_own(root: &Path, metadata: &Metadata, package: &Crate) -> bool {
    metadata.workspace_members.contains(&package.id)
        && !package.folder().starts_with(root.join(VENDORED))
}

fn siblings_texts(all: &[&Crate], package: &Crate) -> Result<Vec<String>> {
    let Some(commit) = package.commit() else {
        return Ok(Vec::new());
    };
    for other in all.iter().filter(|other| {
        other.id != package.id
            && other.is_from_registry()
            && other.license == package.license
            && other.commit().as_ref() == Some(&commit)
    }) {
        let found = texts::beside(other.folder())?;
        if !found.is_empty() {
            return Ok(found);
        }
    }
    Ok(Vec::new())
}

fn described(all: &[&Crate], package: &Crate, list: &List) -> Result<Package> {
    let bare = Package {
        name: package.name.clone(),
        version: package.version.clone(),
        kind: Kind::Rust,
        licence: package.license.clone().unwrap_or_default(),
        source: package.address(),
        texts: Vec::new(),
        open: None,
        held: None,
    };
    let mut found = list.complete(bare, package.folder())?;
    let has_none = found.texts.is_empty() && found.open.is_none();
    if has_none && package.is_from_registry() {
        found.texts = siblings_texts(all, package)?;
    } else if has_none {
        found.texts = texts::of_checkout(package.folder())?;
    }
    Ok(found)
}

fn of_target(
    root: &Path,
    program: &Program<'_>,
    target: &str,
    list: &List,
) -> Result<Vec<Package>> {
    let wanted = shipped(root, program, target)?;
    let metadata = known(root, target)?;
    let mut all: Vec<&Crate> = metadata.packages.iter().collect();
    all.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    let is_known = |(name, version): &&Named| {
        all.iter()
            .any(|one| one.name == *name && one.version == *version)
    };
    if let Some((name, version)) = wanted.iter().find(|one| !is_known(one)) {
        return Err(Problem(format!(
            "cargo metadata does not know {name} {version}"
        )));
    }
    all.iter()
        .filter(|package| wanted.contains(&(package.name.clone(), package.version.clone())))
        .filter(|package| !is_own(root, &metadata, package))
        .map(|package| described(&all, package, list))
        .collect()
}

pub fn packages(
    programs: &[Program<'_>],
    list: &List,
    missing: &mut Vec<String>,
) -> Result<Vec<Package>> {
    let mut found = BTreeMap::new();
    for program in programs {
        let root = program
            .root
            .canonicalize()
            .map_err(|error| Problem(format!("{}: {error}", program.root.display())))?;
        for target in program.targets {
            for package in of_target(&root, program, target, list)? {
                found.insert((package.name.clone(), package.version.clone()), package);
            }
        }
    }
    let bare = found
        .values()
        .filter(|package| package.texts.is_empty() && package.open.is_none());
    missing.extend(bare.map(Package::label));
    Ok(found.into_values().collect())
}
