use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use crate::list::{File, Part, parse};
use crate::{Problem, Result, texts};

pub(crate) fn read(path: &Path) -> Result<Vec<Part>> {
    let folder = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let own = part(path, folder.clone())?;
    let mut parts = Vec::new();
    for name in &own.file.include {
        parts.push(named(path, &folder, name)?);
    }
    parts.insert(0, own);
    once(&parts).map_err(|name| Problem(format!("{}: {name} is listed twice", path.display())))?;
    Ok(parts)
}

fn part(path: &Path, folder: PathBuf) -> Result<Part> {
    let mut file = parse(&texts::read(path)?, &path.display().to_string())?;
    for built in &mut file.built {
        built.from = folder.join(&built.from);
    }
    Ok(Part {
        file,
        folder: Some(folder),
    })
}

fn named(list: &Path, folder: &Path, name: &str) -> Result<Part> {
    let refused = |why: &str| Problem(format!("{}: {name} {why}", list.display()));
    let path = folder
        .join(name)
        .canonicalize()
        .map_err(|_| refused("does not exist"))?;
    if !path.starts_with(repository(folder)?) {
        return Err(refused("lies outside the repository of the app"));
    }
    let inside = path.parent().unwrap_or(&path).to_path_buf();
    let part = part(&path, inside)?;
    if part.file.include.is_empty() {
        Ok(part)
    } else {
        Err(refused("names lists itself, which a named list may not"))
    }
}

fn repository(folder: &Path) -> Result<PathBuf> {
    let folder = folder
        .canonicalize()
        .map_err(|error| Problem(format!("{}: {error}", folder.display())))?;
    let root = folder.ancestors().find(|one| one.join(".git").exists());
    let app = folder.parent().unwrap_or(&folder);
    Ok(root.unwrap_or(app).to_path_buf())
}

fn once(parts: &[Part]) -> std::result::Result<(), String> {
    let mut seen = BTreeSet::new();
    let files: Vec<&File> = parts.iter().map(|part| &part.file).collect();
    let data = files.iter().flat_map(|file| &file.data);
    let data = data.map(|one| (one.name.clone(), one.package.clone().unwrap_or_default()));
    let packages = files.iter().flat_map(|file| &file.package);
    let packages = packages.map(|one| {
        let version = one.version.clone().unwrap_or_default();
        (one.name.clone(), format!("{:?} {version}", one.kind))
    });
    let built = parts.iter().flat_map(|part| {
        let folder = part.folder.clone().unwrap_or_default();
        part.file.built.iter().map(move |one| {
            let file = folder.join(&one.file);
            let file = file.canonicalize().unwrap_or(file);
            (file.display().to_string(), "built".to_owned())
        })
    });
    let mut all = data.chain(packages).chain(built);
    match all.find(|entry| !seen.insert(entry.clone())) {
        Some((name, _)) => Err(name),
        None => Ok(()),
    }
}

/// The path without the steps back in it, also when nothing is there.
pub(crate) fn plain(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut plain, step| {
        if step != Component::ParentDir || !plain.pop() {
            plain.push(step);
        }
        plain
    })
}

pub(crate) fn matching(folder: &Path, pattern: &str) -> Vec<PathBuf> {
    let path = folder.join(pattern);
    let name = path.file_name().and_then(|name| name.to_str());
    let (Some(name), Some(parent)) = (name, path.parent()) else {
        return Vec::new();
    };
    if !name.contains('*') {
        return Vec::from_iter(path.exists().then_some(path));
    }
    let Ok(entries) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|one| fits(name, one))
        })
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

fn fits(pattern: &str, name: &str) -> bool {
    let mut pieces = pattern.split('*');
    let first = pieces.next().unwrap_or_default();
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let mut pieces: Vec<&str> = pieces.collect();
    let Some(last) = pieces.pop() else {
        return rest.is_empty();
    };
    for piece in pieces {
        let Some(at) = rest.find(piece) else {
            return false;
        };
        rest = &rest[at + piece.len()..];
    }
    rest.ends_with(last)
}
