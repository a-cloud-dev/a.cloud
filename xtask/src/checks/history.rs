use std::collections::BTreeSet;
use std::process::Command;

use crate::repo::Repo;

pub fn earlier(repo: &Repo) -> Option<Vec<String>> {
    git(repo, &["rev-parse", "--git-dir"])?;
    let mut revisions = vec!["HEAD".to_owned(), "HEAD^1".to_owned()];
    for main in ["main", "origin/main"] {
        let found = git(repo, &["merge-base", "HEAD", main]);
        revisions.extend(found.map(|revision| revision.trim().to_owned()));
    }
    let mut seen = BTreeSet::new();
    revisions.retain(|revision| {
        let commit = git(repo, &["rev-parse", "--verify", "-q", revision]);
        commit.is_some_and(|commit| seen.insert(commit))
    });
    Some(revisions)
}

pub fn text_at(repo: &Repo, revision: &str, rel: &str) -> Option<String> {
    git(repo, &["show", &format!("{revision}:{rel}")])
}

pub fn git(repo: &Repo, arguments: &[&str]) -> Option<String> {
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
