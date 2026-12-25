use std::path::{Path, PathBuf};

use crate::{Problem, Result};

const NAMES: [&str; 8] = [
    "license",
    "licence",
    "copying",
    "copyright",
    "notice",
    "unlicense",
    "ofl",
    "ufl",
];
const INSIDE: [&str; 5] = [
    "-license",
    "_license",
    "-licence",
    "copyrightnotice",
    "thirdpartynotice",
];
const CODE: [&str; 13] = [
    "rs", "c", "h", "js", "mjs", "cjs", "ts", "py", "toml", "json", "yml", "yaml", "html",
];
const NOT_SHIPPED: [&str; 8] = [
    "tests",
    "test",
    "benches",
    "examples",
    "node_modules",
    "fuzz",
    "target",
    ".git",
];

fn is_text(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let is_code = name
        .rsplit_once('.')
        .is_some_and(|(_, extension)| CODE.contains(&extension));
    !is_code
        && (NAMES.iter().any(|start| name.starts_with(start))
            || INSIDE.iter().any(|part| name.contains(part)))
}

fn is_in_folder_of_texts(folder: &Path) -> bool {
    ["LICENSES", "licenses"].contains(&name(folder))
}

pub fn read(path: &Path) -> Result<String> {
    let bytes =
        std::fs::read(path).map_err(|error| Problem(format!("{}: {error}", path.display())))?;
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    let lines: Vec<&str> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim_end)
        .collect();
    Ok(lines.join("\n").trim_matches('\n').to_owned())
}

fn entries(folder: &Path) -> Result<Vec<PathBuf>> {
    let problem = |error: std::io::Error| Problem(format!("{}: {error}", folder.display()));
    let mut found = std::fs::read_dir(folder)
        .map_err(problem)?
        .map(|entry| entry.map(|entry| entry.path()).map_err(problem))
        .collect::<Result<Vec<_>>>()?;
    found.sort();
    Ok(found)
}

fn name(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
}

fn walk(folder: &Path, is_deep: bool, found: &mut Vec<PathBuf>) -> Result<()> {
    for path in entries(folder)? {
        if path.is_dir() {
            if is_deep && !path.is_symlink() && !NOT_SHIPPED.contains(&name(&path)) {
                walk(&path, true, found)?;
            }
        } else if is_text(name(&path)) || is_in_folder_of_texts(folder) {
            found.push(path);
        }
    }
    Ok(())
}

pub fn in_package(folder: &Path, left_out: &[String]) -> Result<Vec<String>> {
    let mut found = Vec::new();
    walk(folder, true, &mut found)?;
    let is_kept = |path: &PathBuf| {
        let inside = path.strip_prefix(folder).unwrap_or(path);
        !left_out.iter().any(|left| inside == Path::new(left))
    };
    found
        .iter()
        .filter(|path| is_kept(path))
        .map(|path| read(path))
        .collect()
}

pub fn beside(folder: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    walk(folder, false, &mut found)?;
    found.iter().map(|path| read(path)).collect()
}

pub fn of_checkout(folder: &Path) -> Result<Vec<String>> {
    for parent in folder.ancestors().skip(1) {
        let is_root = parent.join(".git").exists();
        let found = if is_root || parent.join("Cargo.toml").is_file() {
            beside(parent)?
        } else {
            Vec::new()
        };
        if is_root || !found.is_empty() {
            return Ok(found);
        }
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn licence_files_are_known_by_name_and_code_is_not() {
        for name in [
            "LICENSE",
            "LICENCE.md",
            "NOTICE.TXT",
            "COPYING",
            "UNLICENSE",
            "TAILWIND-LICENSE.txt",
            "CGATS_LICENSE.txt",
            "THIRD-PARTY-LICENSES.txt",
            "CopyrightNotice.txt",
        ] {
            assert!(is_text(name), "{name}");
        }
        for name in ["license.rs", "README.md", "notice.ts", "licenses.toml"] {
            assert!(!is_text(name), "{name}");
        }
    }
}
