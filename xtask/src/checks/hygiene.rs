use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;
use crate::text::line_of;

const LEFTOVER_SUFFIXES: &[&str] = &[".orig", ".rej"];
const LEFTOVER_FIX: &str =
    "delete the file with git rm; merge and patch leftovers are never committed.";
const FORBIDDEN_LICENSE_FIX: &str = "remove the code and its source; files under that licence are never read or used, the repository stays AGPL-3.0-or-later.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    match repo.tracked() {
        Some(tracked) => {
            for rel in tracked.iter().filter(|rel| is_leftover(rel)) {
                findings.add(rel, 1, "a merge or patch leftover is tracked", LEFTOVER_FIX);
            }
        }
        None => findings.skip("git is not available or this is no git checkout"),
    }
    let marker = forbidden_license();
    for rel in repo.list("", &[])? {
        if rel.ends_with(".md") {
            continue;
        }
        let Some(text) = repo.read_text_or_skip(&rel)? else {
            continue;
        };
        findings.scanned += 1;
        if let Some(offset) = text.find(&marker) {
            findings.add(
                &rel,
                line_of(&text, offset),
                format!("the file mentions the licence `{marker}`"),
                FORBIDDEN_LICENSE_FIX,
            );
        }
    }
    Ok(findings)
}

fn forbidden_license() -> String {
    ["LicenseRef", "SEL"].join("-")
}

fn is_leftover(rel: &str) -> bool {
    LEFTOVER_SUFFIXES.iter().any(|suffix| rel.ends_with(suffix))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    #[test]
    fn leftovers_are_recognised_by_suffix() {
        assert!(is_leftover("crates/api/routes.toml.orig"));
        assert!(is_leftover("a/b.rs.rej"));
        assert!(!is_leftover("a/original.rs"));
    }

    #[test]
    fn the_forbidden_licence_fails_with_file_and_line_but_prose_may_name_it() {
        let marker = forbidden_license();
        let dir = fixture(&[
            (
                "crates/a/src/lib.rs",
                &format!("fn a() {{}}\n// {marker}\n"),
            ),
            ("docs/rule.md", &format!("never use {marker}\n")),
        ]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert_eq!(findings.violations.len(), 1);
        assert_eq!(findings.violations[0].file, "crates/a/src/lib.rs");
        assert_eq!(findings.violations[0].line, 2);
    }
}
