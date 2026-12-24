use crate::error::{Error, Result};
use crate::repo::Repo;
use crate::report::{Findings, Violation};
use std::process::Command;

const VENDOR: &str = "server/vendor";
const LOCK: &str = "server/pnpm-lock.yaml";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    if !repo.dir_exists(VENDOR) {
        findings.skipped.push(VENDOR.to_owned());
        return Ok(findings);
    }
    let packages = repo.list(VENDOR, &["tgz"])?;
    for path in &packages {
        findings.scanned += 1;
        if earlier_contents(repo, path)? {
            findings.push(Violation::new(
                path,
                1,
                "this version was committed before with other content".to_owned(),
                "give the package a new version number, pack it again and remove the old file.",
            ));
        }
    }
    if let Some(lock) = repo.read(LOCK)? {
        findings.scanned += 1;
        for line in misnamed(&lock) {
            findings.push(Violation::new(
                LOCK,
                line,
                "the version is not the one in the name of the package".to_owned(),
                "write the version of the file name here, otherwise a fresh install stops.",
            ));
        }
    }
    Ok(findings)
}

fn misnamed(lock: &str) -> Vec<usize> {
    let mut package: Option<&str> = None;
    let mut lines = Vec::new();
    for (index, line) in lock.lines().enumerate() {
        if line.starts_with("  '") {
            package = line
                .split_once("@file:vendor/")
                .and_then(|(_, rest)| rest.split_once(".tgz':"))
                .map(|(name, _)| name);
        } else if let (Some(name), Some(version)) = (package, line.strip_prefix("    version: "))
            && !name.ends_with(&format!("-{}", version.trim()))
        {
            lines.push(index + 1);
        }
    }
    lines
}

fn earlier_contents(repo: &Repo, path: &str) -> Result<bool> {
    let now = git(repo, &["hash-object", "--", path])?;
    let history = git(
        repo,
        &[
            "log",
            "--all",
            "--format=",
            "--raw",
            "--no-abbrev",
            "--",
            path,
        ],
    )?;
    Ok(history
        .lines()
        .filter_map(|line| line.split_whitespace().nth(3))
        .any(|blob| blob != now.trim() && blob.bytes().any(|digit| digit != b'0')))
}

fn git(repo: &Repo, arguments: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo.root())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;
    use std::path::Path;

    const PACKAGE: &str = "server/vendor/a-cloud-ui-1.0.0.tgz";

    fn commit(root: &Path, content: &str) {
        std::fs::write(root.join(PACKAGE), content).unwrap();
        let identity = [
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
        ];
        for arguments in [&["add", "."][..], &["commit", "-qm", "package"][..]] {
            let status = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(identity)
                .args(arguments)
                .status()
                .unwrap();
            assert!(status.success());
        }
    }

    fn repository(contents: &[&str]) -> (tempfile::TempDir, Findings) {
        let dir = fixture(&[(PACKAGE, "")]);
        assert!(
            Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(["init", "-q"])
                .status()
                .unwrap()
                .success()
        );
        for content in contents {
            commit(dir.path(), content);
        }
        let findings = run(&Repo::new(dir.path())).unwrap();
        (dir, findings)
    }

    fn lock(version: &str) -> String {
        format!(
            "packages:\n\n  '@a-cloud/ui@file:vendor/a-cloud-ui-1.0.0.tgz':\n    version: {version}\n\n  'other@2.0.0':\n    version: 3.0.0\n"
        )
    }

    #[test]
    fn the_lock_names_the_version_of_the_file() {
        assert!(misnamed(&lock("1.0.0")).is_empty());
        assert_eq!(misnamed(&lock("0.9.0")), [4]);
    }

    #[test]
    fn a_version_keeps_its_content() {
        let (_, findings) = repository(&["one"]);

        assert!(!findings.failed());
        assert_eq!(findings.scanned, 1);
    }

    #[test]
    fn the_same_version_with_other_content_is_refused() {
        assert!(repository(&["one", "two"]).1.failed());
    }

    #[test]
    fn a_change_that_is_not_committed_yet_is_refused_too() {
        let (dir, _) = repository(&["one"]);
        std::fs::write(dir.path().join(PACKAGE), "two").unwrap();

        assert!(run(&Repo::new(dir.path())).unwrap().failed());
    }
}
