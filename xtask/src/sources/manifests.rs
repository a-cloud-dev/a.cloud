use crate::error::Result;
use crate::repo::Repo;
use crate::text::line_where;
use std::collections::BTreeMap;

pub struct Dependency {
    pub name: String,
    pub target_dir: Option<String>,
    pub line: usize,
}

pub fn package_name(manifest: &toml::Table) -> Option<String> {
    manifest
        .get("package")?
        .get("name")?
        .as_str()
        .map(str::to_owned)
}

pub fn parse(repo: &Repo, dir: &str) -> Result<Option<(String, toml::Table)>> {
    repo.toml(&format!("{dir}/Cargo.toml"))
}

pub fn workspace_paths(repo: &Repo) -> Result<BTreeMap<String, String>> {
    let mut paths = BTreeMap::new();
    let Some((_, root)) = parse(repo, ".")? else {
        return Ok(paths);
    };
    let deps = root
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(toml::Value::as_table);
    for (name, value) in deps.into_iter().flatten() {
        if let Some(path) = value.get("path").and_then(toml::Value::as_str) {
            paths.insert(name.clone(), normalize(path));
        }
    }
    Ok(paths)
}

pub fn dependencies(
    text: &str,
    manifest: &toml::Table,
    dir: &str,
    workspace: &BTreeMap<String, String>,
) -> Vec<Dependency> {
    let mut found = Vec::new();
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        let Some(table) = manifest.get(section).and_then(toml::Value::as_table) else {
            continue;
        };
        for (name, value) in table {
            let target = value
                .get("path")
                .and_then(toml::Value::as_str)
                .map(|p| normalize(&format!("{dir}/{p}")))
                .or_else(|| workspace.get(name).cloned());
            found.push(Dependency {
                name: name.clone(),
                target_dir: target,
                line: key_line(text, name),
            });
        }
    }
    found
}

pub fn key_line(text: &str, key: &str) -> usize {
    line_where(text, |line| {
        let rest = line.trim_start().strip_prefix(key);
        rest.is_some_and(|rest| rest.trim_start().starts_with(['=', '.']))
    })
}

pub fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_resolves_dots() {
        assert_eq!(normalize("crates/dav/../core"), "crates/core");
        assert_eq!(normalize("./server"), "server");
    }

    #[test]
    fn key_line_finds_dotted_and_plain_keys() {
        let text = "[dependencies]\nserde.workspace = true\nacloud-core = { path = \"x\" }\n";
        assert_eq!(key_line(text, "serde"), 2);
        assert_eq!(key_line(text, "acloud-core"), 3);
    }
}
