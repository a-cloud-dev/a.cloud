use crate::error::Result;
use crate::repo::{Repo, SourceFile};
use crate::report::{Findings, Violation};

const FOLDER: &str = "server/tests";
const MANIFEST: &str = "server/Cargo.toml";
const GUEST_SOURCES: &str = "server/tests/fixtures/";
const FIX: &str = "add `mod <name>;` to server/tests/suite.rs. Only a test that changes the state of the whole process or measures it gets its own `[[test]]` in server/Cargo.toml: every program links the whole server again.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    if !repo.dir_exists(FOLDER) {
        findings.skip("server/tests does not exist yet");
        return Ok(findings);
    }
    let manifest = repo.read(MANIFEST)?.unwrap_or_default();
    let files = repo.files(FOLDER, &["rs"])?;
    let tests = files
        .iter()
        .filter(|file| !file.rel.starts_with(GUEST_SOURCES));
    for file in tests {
        findings.scanned += 1;
        if !is_reached(&file.rel, &files, &manifest) {
            findings.push(Violation::new(
                &file.rel,
                1,
                "no test program contains this file, so its tests never run",
                FIX,
            ));
        }
    }
    Ok(findings)
}

fn is_reached(rel: &str, files: &[SourceFile], manifest: &str) -> bool {
    let inside = rel.trim_start_matches("server/tests/");
    let module = module_name(inside);
    let declared = format!("mod {module};");
    let by_path = format!("{inside}\"]");
    manifest
        .lines()
        .any(|line| line.trim() == format!("name = \"{module}\""))
        || files.iter().filter(|other| other.rel != rel).any(|other| {
            other
                .text
                .lines()
                .any(|line| line.trim() == declared || line.trim().ends_with(&by_path))
        })
}

fn module_name(inside: &str) -> &str {
    let stem = inside.trim_end_matches(".rs");
    let folder = stem
        .strip_suffix("/main")
        .or_else(|| stem.strip_suffix("/mod"))
        .unwrap_or(stem);
    folder.rsplit('/').next().unwrap_or(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    #[test]
    fn a_test_file_nobody_includes_is_reported() {
        let dir = fixture(&[
            (
                "server/Cargo.toml",
                "[[test]]\nname = \"suite\"\n\n[[test]]\nname = \"stall\"\n",
            ),
            (
                "server/tests/suite.rs",
                "mod files;\n#[path = \"mail/main.rs\"]\nmod mail;\n",
            ),
            ("server/tests/stall.rs", ""),
            ("server/tests/files.rs", ""),
            ("server/tests/mail/main.rs", "mod rules;\n"),
            ("server/tests/mail/rules.rs", ""),
            ("server/tests/forgotten.rs", ""),
            ("server/tests/fixtures/guest/src/lib.rs", ""),
        ]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        let files: Vec<_> = findings
            .violations
            .iter()
            .map(|v| v.file.as_str())
            .collect();
        assert_eq!(files, ["server/tests/forgotten.rs"]);
    }
}
