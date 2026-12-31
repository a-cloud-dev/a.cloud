use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use crate::error::{Error, Result};
use crate::repo::Repo;

pub fn run(dir: &Path, arguments: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(arguments)
        .output()
        .map_err(|error| Error::new(format!("git could not be run: {error}")))?;
    if !output.status.success() {
        return Err(Error::new(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn names(dir: &Path, arguments: &[&str]) -> Result<Vec<String>> {
    let listed = run(dir, arguments)?;
    let names = listed.split('\0').filter(|name| !name.is_empty());
    Ok(names.map(str::to_owned).collect())
}

pub fn ignores(dir: &Path, path: &str) -> bool {
    run(dir, &["check-ignore", "-q", "--", path]).is_ok()
}

pub fn earlier(repo: &Repo) -> Option<Vec<String>> {
    let ask = |arguments: &[&str]| run(repo.root(), arguments).ok();
    ask(&["rev-parse", "--git-dir"])?;
    let mut revisions = vec!["HEAD".to_owned(), "HEAD^1".to_owned()];
    for main in ["main", "origin/main"] {
        let found = ask(&["merge-base", "HEAD", main]);
        revisions.extend(found.map(|revision| revision.trim().to_owned()));
    }
    let mut seen = BTreeSet::new();
    revisions.retain(|revision| {
        let commit = ask(&["rev-parse", "--verify", "-q", revision]);
        commit.is_some_and(|commit| seen.insert(commit))
    });
    Some(revisions)
}

pub fn text_at(repo: &Repo, revision: &str, rel: &str) -> Option<String> {
    run(repo.root(), &["show", &format!("{revision}:{rel}")]).ok()
}
