use crate::error::{Error, Result};
use crate::repo::Repo;
use crate::report::{Findings, Violation};
use toml::Table;

const DENIED_LINTS: &[&str] = &[
    "allow_attributes",
    "cognitive_complexity",
    "dbg_macro",
    "expect_used",
    "panic",
    "todo",
    "too_many_lines",
    "unimplemented",
    "unwrap_used",
];
const THRESHOLDS: &[(&str, i64)] = &[
    ("cognitive-complexity-threshold", 15),
    ("too-many-lines-threshold", 60),
];
const REQUIRED_FILES: &[(&str, &str)] = &[
    (
        "README.md",
        "say in it what the app does and how it is built and tested.",
    ),
    (
        "SCORECARD.md",
        "list in it the functions of the original, each worse, equal or better, with the test or measurement that proves it.",
    ),
];
const LINTS_FIX: &str =
    "set it to \"deny\" under [lints.clippy], as in a.cloud, and fix what clippy reports.";
const THRESHOLD_FIX: &str = "use the value of a.cloud's clippy.toml.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for &(file, fix) in REQUIRED_FILES {
        findings.scanned += 1;
        if !repo.file_exists(file) {
            findings.push(Violation::new(file, 1, "the file is missing", fix));
        }
    }
    let manifest = table(repo, "Cargo.toml")?;
    let clippy = manifest
        .get("lints")
        .and_then(|lints| lints.get("clippy"))
        .and_then(toml::Value::as_table);
    for lint in DENIED_LINTS {
        let level = clippy
            .and_then(|lints| lints.get(*lint))
            .and_then(toml::Value::as_str);
        if level != Some("deny") {
            findings.push(Violation::new(
                "Cargo.toml",
                1,
                format!("the lint `{lint}` is not denied"),
                LINTS_FIX,
            ));
        }
    }
    let settings = table(repo, "clippy.toml")?;
    for (name, most) in THRESHOLDS {
        let set = settings.get(*name).and_then(toml::Value::as_integer);
        if set.is_none_or(|set| set > *most) {
            findings.push(Violation::new(
                "clippy.toml",
                1,
                format!("`{name}` has to be {most} at most"),
                THRESHOLD_FIX,
            ));
        }
    }
    findings.scanned += 2;
    Ok(findings)
}

fn table(repo: &Repo, rel: &str) -> Result<Table> {
    repo.read(rel)?
        .unwrap_or_default()
        .parse()
        .map_err(|error| Error::new(format!("{rel}: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const CLIPPY: &str = "too-many-lines-threshold = 60\ncognitive-complexity-threshold = 15\n";

    fn manifest() -> String {
        let lints: String = DENIED_LINTS
            .iter()
            .map(|lint| format!("{lint} = \"deny\"\n"))
            .collect();
        format!("[package]\nname = \"wiki\"\n\n[lints.clippy]\n{lints}")
    }

    fn problems(files: &[(&str, &str)]) -> Vec<String> {
        let dir = fixture(files);
        run(&Repo::new(dir.path()))
            .unwrap()
            .violations
            .into_iter()
            .map(|violation| format!("{}: {}", violation.file, violation.problem))
            .collect()
    }

    #[test]
    fn a_plugin_with_the_lints_of_the_cloud_passes() {
        let found = problems(&[
            ("Cargo.toml", &manifest()),
            ("clippy.toml", CLIPPY),
            ("README.md", "# Wiki\n"),
            ("SCORECARD.md", "# Wiki\n"),
        ]);

        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn missing_files_weaker_lints_and_higher_thresholds_are_named() {
        let weaker = manifest().replace("panic = \"deny\"", "panic = \"warn\"");
        let found = problems(&[
            ("Cargo.toml", &weaker),
            ("clippy.toml", &CLIPPY.replace("60", "90")),
            ("README.md", "# Wiki\n"),
        ]);

        assert_eq!(
            found,
            [
                "SCORECARD.md: the file is missing",
                "Cargo.toml: the lint `panic` is not denied",
                "clippy.toml: `too-many-lines-threshold` has to be 60 at most",
            ]
        );
    }

    #[test]
    fn a_plugin_without_any_settings_misses_every_lint() {
        let found = problems(&[("README.md", ""), ("SCORECARD.md", "")]);

        assert_eq!(found.len(), DENIED_LINTS.len() + THRESHOLDS.len());
    }
}
