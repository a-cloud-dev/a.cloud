use crate::error::{Error, Result};
use crate::repo::Repo;
use acloud_licences::{List, Open, Program, Shipped, collect, render, unfit};
use std::fmt::Write as _;
use std::io::Write;

pub const FILE: &str = "THIRD-PARTY-LICENCES.txt";
pub const MADE_FROM: &str = "Made from: ";
const TITLE: &str = "Open source software in a.cloud";
const LINUX: [&str; 2] = ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"];
const SERVER: [&str; 6] = [
    "--package",
    "acloud",
    "--package",
    "acloud-render",
    "--package",
    "acloud-extract",
];
const EMBED: [&str; 4] = [
    "--package",
    "acloud-embed",
    "--features",
    "acloud-embed/onnx",
];
const PAGE_TOOLS: [&str; 3] = ["tailwindcss", "vite", "vite>rolldown"];
const DATA: [&str; 2] = ["Rust standard library", "pgvector"];

pub fn write(repo: &Repo, out: &mut impl Write) -> Result<bool> {
    let (text, doubts) = generate(repo)?;
    let path = repo.root().join(FILE);
    std::fs::write(&path, &text).map_err(|source| Error::io(&path, &source))?;
    let summary = text.lines().nth(2).unwrap_or_default();
    writeln!(out, "{FILE}: {summary}").map_err(|source| Error::io(&path, &source))?;
    for doubt in doubts {
        writeln!(out, "Doubt about {}: {}", doubt.name, doubt.what)
            .map_err(|source| Error::io(&path, &source))?;
    }
    Ok(true)
}

fn generate(repo: &Repo) -> Result<(String, Vec<Open>)> {
    let shipped = Shipped {
        programs: &[
            Program {
                root: repo.root(),
                arguments: &SERVER,
                targets: &LINUX,
            },
            Program {
                root: repo.root(),
                arguments: &EMBED,
                targets: &LINUX,
            },
        ],
        page: Some(repo.root().join("server")),
        page_tools: &PAGE_TOOLS,
        data: &DATA,
    };
    let problem = |problem: acloud_licences::Problem| Error::new(problem.to_string());
    let list = List::shared().map_err(problem)?;
    let packages = collect(&shipped, &list).map_err(problem)?;
    let mut refused = String::new();
    for package in packages.iter().filter(|package| unfit(&package.licence)) {
        write!(refused, " {} ({})", package.label(), package.licence)
            .map_err(|error| Error::new(error.to_string()))?;
    }
    if !refused.is_empty() {
        return Err(Error::new(format!(
            "not known to go together with AGPL-3.0:{refused}. Clear this before anything else, the list is no way around it"
        )));
    }
    let text = format!(
        "{}\n{MADE_FROM}{}\n",
        render(TITLE, &packages).trim_end(),
        fingerprint(repo)?
    );
    Ok((text, list.doubts(&packages)))
}

pub fn fingerprint(repo: &Repo) -> Result<String> {
    let mut hasher = blake3::Hasher::new();
    let mut add = |name: &str, text: &str| {
        hasher.update(name.as_bytes());
        hasher.update(&[0]);
        hasher.update(text.as_bytes());
        hasher.update(&[0]);
    };
    add("Cargo.lock", &foreign(&read(repo, "Cargo.lock")?));
    add("pnpm-lock.yaml", &read(repo, "server/pnpm-lock.yaml")?);
    let page: serde_json::Value = serde_json::from_str(&read(repo, "server/package.json")?)
        .map_err(|error| Error::new(format!("server/package.json: {error}")))?;
    add("package.json", &page["dependencies"].to_string());
    for manifest in manifests(repo)? {
        add(&manifest, &wanted(&manifest, &read(repo, &manifest)?)?);
    }
    for folder in ["vendor/acloud-licences/src", "vendor/acloud-licences/data"] {
        for file in repo.list(folder, &[])? {
            add(&file, &read(repo, &file)?);
        }
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn read(repo: &Repo, name: &str) -> Result<String> {
    repo.read(name)?
        .ok_or_else(|| Error::new(format!("{name} is missing")))
}

fn manifests(repo: &Repo) -> Result<Vec<String>> {
    let mut found = vec!["Cargo.toml".to_owned(), "server/Cargo.toml".to_owned()];
    for folder in ["crates", "vendor"] {
        found.extend(
            repo.list(folder, &["toml"])?
                .into_iter()
                .filter(|name| name.split('/').count() == 3 && name.ends_with("/Cargo.toml")),
        );
    }
    Ok(found)
}

fn foreign(lock: &str) -> String {
    lock.split("\n\n")
        .map(|package| {
            let is_own = !package.contains("\nsource = ");
            package
                .lines()
                .filter(|line| !(is_own && line.starts_with("version = \"")))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn wanted(name: &str, manifest: &str) -> Result<String> {
    let table: toml::Table = manifest
        .parse()
        .map_err(|error| Error::new(format!("{name}: {error}")))?;
    let workspace = table
        .get("workspace")
        .and_then(|all| all.get("dependencies"));
    let parts = ["dependencies", "features", "target", "patch"]
        .into_iter()
        .filter_map(|key| Some((key, table.get(key)?)))
        .chain(workspace.map(|found| ("workspace", found)));
    Ok(parts
        .map(|(key, value)| format!("{key} = {value}\n"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const LOCK: &str = "version = 4\n\n[[package]]\nname = \"acloud\"\nversion = \"0.6.0\"\ndependencies = [\"serde\"]\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry\"\n";

    fn print(lock: &str, manifest: &str) -> String {
        let dir = fixture(&[
            ("Cargo.lock", lock),
            ("Cargo.toml", "[workspace]"),
            ("server/Cargo.toml", manifest),
            ("server/pnpm-lock.yaml", "x"),
            ("server/package.json", "{}"),
        ]);
        fingerprint(&Repo::new(dir.path())).unwrap()
    }

    #[test]
    fn our_own_version_does_not_ask_for_a_new_file_and_a_foreign_one_does() {
        let manifest = "[package]\nversion = \"1.0.0\"\n[dependencies]\nserde = \"1\"\n";
        let before = print(LOCK, manifest);

        let released = LOCK.replace("0.6.0", "0.7.0");
        assert_eq!(
            print(&released, &manifest.replace("1.0.0", "2.0.0")),
            before
        );

        assert_ne!(print(&LOCK.replace("1.0.0", "1.0.1"), manifest), before);
    }

    #[test]
    fn a_tool_that_becomes_a_part_of_the_server_asks_for_a_new_file() {
        let tool = "[dev-dependencies]\nserde = \"1\"\n";
        let part = "[dependencies]\nserde = \"1\"\n";

        assert_ne!(print(LOCK, tool), print(LOCK, part));
    }
}
