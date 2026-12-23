use std::process::Command;

use super::rules::{LIST, Rules};
use crate::error::Result;
use crate::repo::Repo;

pub struct Base {
    pub name: String,
    pub rules: Rules,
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
    for revision in revisions {
        if let Some(text) = git(repo, &["show", &format!("{revision}:{LIST}")]) {
            bases.push(Base {
                name: revision.chars().take(8).collect(),
                rules: Rules::parse(&text)?,
            });
        }
    }
    Ok(Some(bases))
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
