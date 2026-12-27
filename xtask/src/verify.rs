use crate::checks;
use crate::error::{Error, Result};
use crate::repo::Repo;
use crate::report::{self, Findings};
use std::io::Write;

pub struct Options {
    pub rules: Option<String>,
    pub only: Option<String>,
    pub strict: bool,
}

pub fn run(repo: &Repo, options: &Options, out: &mut impl Write) -> Result<bool> {
    let checks = checks::rules(options.rules.as_deref())?;
    let selected: Vec<&checks::Check> = match &options.only {
        Some(name) => vec![checks::find(checks, name).ok_or_else(|| {
            Error::new(format!(
                "unknown check `{name}`; available: {}",
                checks::names(checks).join(", ")
            ))
        })?],
        None => checks.iter().collect(),
    };
    let (mut passed, mut failed, mut skipped) = (0usize, 0usize, 0usize);
    for (check, findings) in selected.iter().zip(all_at_once(repo, &selected)) {
        report::render(check.name, &findings, out)?;
        let is_skipped = !findings.skipped.is_empty();
        skipped += usize::from(is_skipped);
        if findings.failed() || (options.strict && is_skipped) {
            failed += 1;
        } else {
            passed += 1;
        }
    }
    writeln!(
        out,
        "verify: {passed} passed, {failed} failed, {skipped} with skipped parts"
    )?;
    if skipped > 0 {
        writeln!(
            out,
            "SKIPPED parts check folders that do not exist yet; use --strict to fail on them."
        )?;
    }
    Ok(failed == 0)
}

fn all_at_once(repo: &Repo, selected: &[&checks::Check]) -> Vec<Findings> {
    std::thread::scope(|scope| {
        let running: Vec<_> = selected
            .iter()
            .map(|check| scope.spawn(|| (check.run)(repo)))
            .collect();
        running
            .into_iter()
            .zip(selected)
            .map(|(run, check)| {
                run.join()
                    .unwrap_or_else(|_| Err(Error::new("the check ended by itself".to_owned())))
                    .unwrap_or_else(|error| error_findings(check.name, &error))
            })
            .collect()
    })
}

fn error_findings(name: &str, error: &Error) -> Findings {
    let mut findings = Findings::default();
    findings.push(crate::report::Violation::new(
        name,
        1,
        format!("the check could not run: {error}"),
        "fix the file named in the message, then run the check again.",
    ));
    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn verify(files: &[(&str, &str)], only: Option<&str>, strict: bool) -> (bool, String) {
        let dir = fixture(files);
        let mut out = Vec::new();
        let options = Options {
            rules: None,
            only: only.map(str::to_owned),
            strict,
        };
        let ok = run(&Repo::new(dir.path()), &options, &mut out).unwrap();
        (ok, String::from_utf8(out).unwrap())
    }

    #[test]
    fn only_runs_one_check_and_reports_violations_with_fixes() {
        let (ok, text) = verify(
            &[("crates/core/src/lib.rs", "// no\nfn a() {}\n")],
            Some("comments"),
            false,
        );
        assert!(!ok);
        assert!(text.contains("crates/core/src/lib.rs:1: [comments] comment"));
        assert!(text.contains("verify: 0 passed, 1 failed"));
        assert!(!text.contains("boundaries"));
    }

    #[test]
    fn unknown_check_names_list_the_available_ones() {
        let dir = fixture(&[]);
        let options = Options {
            rules: None,
            only: Some("nope".to_owned()),
            strict: false,
        };
        let error = run(&Repo::new(dir.path()), &options, &mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains("available: boundaries"));
    }

    #[test]
    fn the_rules_for_a_plugin_look_at_all_of_its_folder() {
        let page = "x\n".repeat(301);
        let dir = fixture(&[
            ("page/index.tsx", page.as_str()),
            ("src/lib.rs", "// no\nfn a() {}\n"),
        ]);
        let options = Options {
            rules: Some("plugin".to_owned()),
            only: None,
            strict: false,
        };
        let mut out = Vec::new();

        let ok = run(&Repo::new(dir.path()), &options, &mut out).unwrap();

        let text = String::from_utf8(out).unwrap();
        assert!(!ok);
        assert!(text.contains("page/index.tsx:301: [size]"), "{text}");
        assert!(text.contains("src/lib.rs:1: [comments]"), "{text}");
        assert!(!text.contains("feature-map"), "{text}");
    }

    #[test]
    fn skipped_parts_pass_normally_and_fail_when_strict() {
        let files = [("crates/core/src/lib.rs", "fn a() {}\n")];
        assert!(verify(&files, Some("size"), false).0);
        assert!(!verify(&files, Some("size"), true).0);
    }
}
