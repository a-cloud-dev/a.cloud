use std::collections::BTreeSet;
use std::process::Command;

use super::rules::{LIST, Rules};
use crate::error::Result;
use crate::repo::Repo;

pub struct Base {
    pub name: String,
    pub rules: Rules,
    pub files: Vec<String>,
    pub moved: Vec<(String, String)>,
}

pub fn bases(repo: &Repo) -> Result<Option<Vec<Base>>> {
    if git(repo, &["rev-parse", "--git-dir"]).is_none() {
        return Ok(None);
    }
    let mut revisions = vec!["HEAD".to_owned(), "HEAD^1".to_owned()];
    for main in ["main", "origin/main"] {
        let found = git(repo, &["merge-base", "HEAD", main]);
        revisions.extend(found.map(|revision| revision.trim().to_owned()));
    }
    let mut bases = Vec::new();
    let mut seen = BTreeSet::new();
    for revision in revisions {
        let commit = git(repo, &["rev-parse", "--verify", "-q", &revision]);
        if commit.is_none_or(|commit| !seen.insert(commit)) {
            continue;
        }
        if let Some(text) = git(repo, &["show", &format!("{revision}:{LIST}")]) {
            bases.push(Base {
                name: revision.chars().take(8).collect(),
                rules: Rules::parse(&text)?,
                files: files(repo, &revision),
                moved: moved(repo, &revision),
            });
        }
    }
    Ok(Some(bases))
}

fn files(repo: &Repo, revision: &str) -> Vec<String> {
    let listed = git(repo, &["ls-tree", "-r", "-z", "--name-only", revision]);
    let listed = listed.unwrap_or_default();
    let names = listed.split('\0').filter(|name| !name.is_empty());
    names.map(str::to_owned).collect()
}

fn moved(repo: &Repo, revision: &str) -> Vec<(String, String)> {
    let arguments = [
        "diff",
        "-M",
        "--diff-filter=R",
        "--name-status",
        "-z",
        revision,
    ];
    let listed = git(repo, &arguments).unwrap_or_default();
    let parts: Vec<&str> = listed.split('\0').collect();
    parts
        .as_chunks::<3>()
        .0
        .iter()
        .map(|[_, from, to]| ((*from).to_owned(), (*to).to_owned()))
        .collect()
}

fn git(repo: &Repo, arguments: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo.root())
        .args(arguments)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}
