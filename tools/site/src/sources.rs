use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::error::{Error, Result, read_toml};

const OWN: &str = "core";
const FETCH: [&str; 5] = ["fetch", "--quiet", "--depth", "1", "--filter=blob:none"];
const CHECK_OUT: [&str; 5] = ["checkout", "--quiet", "--force", "--detach", "FETCH_HEAD"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    repository: String,
    commit: Option<String>,
    #[serde(default)]
    only: Vec<String>,
}

pub struct Source {
    pub root: PathBuf,
    pub web: String,
    revision: String,
}

impl Source {
    pub fn address_of(&self, file: &str) -> String {
        let kind = if self.root.join(file).is_dir() {
            "tree"
        } else {
            "blob"
        };
        format!("{}/{kind}/{}/{file}", self.web, self.revision)
    }
}

pub type Sources = BTreeMap<String, Source>;

pub fn open(root: &Path, instead: &BTreeMap<String, PathBuf>) -> Result<Sources> {
    let listed: BTreeMap<String, Named> = read_toml(&root.join("site/sources.toml"))?;
    if let Some(unknown) = instead.keys().find(|name| !listed.contains_key(*name)) {
        return Err(Error::new(format!("no source is called {unknown}")));
    }
    listed
        .into_iter()
        .map(|(name, named)| {
            let own = (name == OWN).then(|| root.to_path_buf());
            let folder = match instead.get(&name).cloned().or(own) {
                Some(folder) => folder,
                None => fetched(root, &name, &named)?,
            };
            let source = Source {
                root: folder,
                web: named.repository,
                revision: named.commit.unwrap_or_else(|| "main".to_owned()),
            };
            Ok((name, source))
        })
        .collect()
}

fn fetched(root: &Path, name: &str, named: &Named) -> Result<PathBuf> {
    let commit = named
        .commit
        .as_deref()
        .ok_or_else(|| Error::new(format!("site/sources.toml names no commit for {name}")))?;
    let folder = root.join("target/site-sources").join(name);
    if git(&folder, &["rev-parse", "HEAD"]).is_ok_and(|head| head.trim() == commit) {
        return Ok(folder);
    }
    std::fs::create_dir_all(&folder).map_err(|cause| Error::about(folder.display(), cause))?;
    let address = format!("{}.git", named.repository);
    git(&folder, &["init", "--quiet"])?;
    git(&folder, &["config", "remote.origin.url", &address])?;
    let mut only = vec!["sparse-checkout", "set", "--no-cone"];
    match named.only.as_slice() {
        [] => only.push("/*"),
        chosen => only.extend(chosen.iter().map(String::as_str)),
    }
    git(&folder, &only)?;
    git(&folder, &[&FETCH[..], &["origin", commit]].concat())?;
    git(&folder, &CHECK_OUT)?;
    Ok(folder)
}

fn git(folder: &Path, arguments: &[&str]) -> Result<String> {
    if !folder.is_dir() {
        return Err(Error::new(format!("{} is no folder", folder.display())));
    }
    let answer = Command::new("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CEILING_DIRECTORIES", folder.parent().unwrap_or(folder))
        .arg("-C")
        .arg(folder)
        .args(arguments)
        .output()
        .map_err(|cause| Error::about("git", cause))?;
    if !answer.status.success() {
        let said = String::from_utf8_lossy(&answer.stderr);
        return Err(Error::about(
            format!("git {}", arguments.join(" ")),
            said.trim(),
        ));
    }
    Ok(String::from_utf8_lossy(&answer.stdout).into_owned())
}
