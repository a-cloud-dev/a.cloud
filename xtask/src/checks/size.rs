use crate::error::Result;
use crate::repo::{Repo, is_generated, is_lockfile, is_vendored};
use crate::report::{Findings, Violation};

const RUST_LIMIT: usize = 400;
const WEB_LIMIT: usize = 300;
const WEB_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "mjs", "css", "html"];

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for file in repo.files("", &["rs"])? {
        inspect(&file.rel, &file.text, RUST_LIMIT, &mut findings);
    }
    if web(repo, "server", &mut findings)? == 0 {
        findings.skip("server/ has no frontend source files yet");
    }
    Ok(findings)
}

pub fn run_plugin(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for file in repo.files("", &["rs"])? {
        inspect(&file.rel, &file.text, RUST_LIMIT, &mut findings);
    }
    web(repo, "", &mut findings)?;
    Ok(findings)
}

fn web(repo: &Repo, dir: &str, findings: &mut Findings) -> Result<usize> {
    let files = repo.files(dir, WEB_EXTENSIONS)?;
    for file in &files {
        inspect(&file.rel, &file.text, WEB_LIMIT, findings);
    }
    Ok(files.len())
}

fn inspect(rel: &str, text: &str, limit: usize, findings: &mut Findings) {
    if is_generated(rel, text) || is_lockfile(rel) || is_vendored(rel) {
        return;
    }
    findings.scanned += 1;
    let lines = text.lines().count();
    if lines > limit {
        findings.push(Violation::new(
            rel,
            limit + 1,
            format!("file has {lines} lines, the limit is {limit}"),
            "split it by responsibility into smaller modules or components, moving whole items so each file reads on its own; do not shrink it by deleting tests or joining lines.",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn lines(count: usize) -> String {
        "x\n".repeat(count)
    }

    #[test]
    fn rust_over_400_and_web_over_300_fail_at_the_first_excess_line() {
        let dir = fixture(&[
            ("crates/core/src/big.rs", &lines(401)),
            ("server/resources/js/big.tsx", &lines(301)),
        ]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        let found: Vec<(&str, usize)> = findings
            .violations
            .iter()
            .map(|v| (v.file.as_str(), v.line))
            .collect();
        assert_eq!(
            found,
            [
                ("crates/core/src/big.rs", 401),
                ("server/resources/js/big.tsx", 301)
            ]
        );
    }

    #[test]
    fn files_at_the_limit_generated_files_and_lockfiles_pass() {
        let dir = fixture(&[
            ("crates/core/src/ok.rs", &lines(400)),
            ("server/resources/js/ok.tsx", &lines(300)),
            ("server/resources/js/types/generated/api.ts", &lines(5000)),
            ("server/pnpm-lock.yaml", &lines(5000)),
            (
                "crates/core/src/gen.rs",
                &format!("// @generated\n{}", lines(900)),
            ),
        ]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert!(!findings.failed());
        assert!(findings.skipped.is_empty());
    }

    #[test]
    fn missing_frontend_is_skipped_loudly() {
        let dir = fixture(&[("crates/core/src/ok.rs", "fn a() {}\n")]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert_eq!(
            findings.skipped,
            ["server/ has no frontend source files yet"]
        );
    }
}
