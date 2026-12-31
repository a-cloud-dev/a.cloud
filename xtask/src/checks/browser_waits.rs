use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;

const FOLDERS: [&str; 2] = ["server/resources/e2e", "server/resources/e2e-plugins"];
const MEASUREMENT: &str = ".measure.ts";
const WAIT: &str = "waitForTimeout(";
const MAY_WAIT: [(&str, usize, &str); 2] = [
    (
        "server/resources/e2e-plugins/boundary.spec.ts",
        1,
        "nothing a hostile realm sends may arrive, and no later event tells that it did not",
    ),
    (
        "server/resources/e2e-plugins/surface.spec.ts",
        1,
        "nothing a hostile surface sends may arrive, and no later event tells that it did not",
    ),
];
const PROBLEM: &str =
    "a browser test waits for a fixed time, so it depends on the speed of the machine";
const FIX: &str = "wait for what should happen (`expect`, `expect.poll`, a response), let the clock of the page run with `timePasses` of e2e/support/moments.ts, or to show that something does not happen wait for a later sure event. Speed is measured in a `*.measure.ts`. Only without such an event add the file to MAY_WAIT in xtask with its reason.";
const STALE: &str = "MAY_WAIT allows more fixed waits than this file has";
const STALE_FIX: &str =
    "lower the number in xtask/src/checks/browser_waits.rs or remove the entry.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for folder in FOLDERS {
        for file in repo.files(folder, &["ts", "tsx"])? {
            if file.rel.ends_with(MEASUREMENT) {
                continue;
            }
            findings.scanned += 1;
            let allowed = MAY_WAIT
                .iter()
                .find(|(path, ..)| *path == file.rel)
                .map_or(0, |(_, count, _)| *count);
            let waits: Vec<usize> = file.text.match_indices(WAIT).map(|(at, _)| at).collect();
            for offset in waits.iter().skip(allowed) {
                findings.at(&file, *offset, PROBLEM, FIX);
            }
            if waits.len() < allowed {
                findings.add(&file.rel, 1, STALE, STALE_FIX);
            }
        }
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const ONE: &str = "await page.waitForTimeout(500)\n";
    const TWO: &str = "await page.waitForTimeout(500)\nawait page.waitForTimeout(500)\n";

    fn reported(files: &[(&str, &str)]) -> Vec<(String, usize)> {
        let dir = fixture(files);
        let findings = run(&Repo::new(dir.path())).unwrap();
        findings
            .violations
            .iter()
            .map(|v| (v.file.clone(), v.line))
            .collect()
    }

    #[test]
    fn a_fixed_wait_is_reported_in_tests_and_not_in_measurements() {
        let found = reported(&[
            ("server/resources/e2e/files.spec.ts", ONE),
            ("server/resources/e2e/support/people.ts", ONE),
            ("server/resources/e2e-plugins/pages.measure.ts", ONE),
            ("server/resources/js/app.ts", ONE),
        ]);

        let files: Vec<_> = found.iter().map(|(file, _)| file.as_str()).collect();
        assert_eq!(
            files,
            [
                "server/resources/e2e/files.spec.ts",
                "server/resources/e2e/support/people.ts"
            ]
        );
    }

    #[test]
    fn an_allowed_file_gets_no_second_wait_and_loses_an_entry_it_no_longer_needs() {
        let found = reported(&[
            ("server/resources/e2e-plugins/boundary.spec.ts", TWO),
            ("server/resources/e2e-plugins/surface.spec.ts", ""),
        ]);

        assert_eq!(
            found,
            [
                (
                    "server/resources/e2e-plugins/boundary.spec.ts".to_owned(),
                    2
                ),
                ("server/resources/e2e-plugins/surface.spec.ts".to_owned(), 1)
            ]
        );
    }
}
