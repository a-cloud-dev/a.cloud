use crate::repo::Repo;
use crate::report::Findings;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

pub fn fixture(files: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (rel, content) in files {
        let path = dir.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    dir
}

pub fn git(dir: &Path, arguments: &[&str]) {
    let who = [
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.invalid",
    ];
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(who)
        .args(arguments)
        .status();
    assert!(status.unwrap().success());
}

pub fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", "step"]);
}

pub fn found(run: fn(&Repo) -> crate::error::Result<Findings>, files: &[(&str, &str)]) -> Findings {
    run(&Repo::new(fixture(files).path())).unwrap()
}
