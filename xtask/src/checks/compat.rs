use crate::error::{Error, Result};
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::tests_ref;
use crate::text::{self, line_with};
use serde::Deserialize;

pub const PATH: &str = "docs/nextcloud-compat.toml";
pub const REPOSITORY: &str = "nextcloud/server";
pub const PINNED_COMMIT: &str = "4c37b91eea15cd91536d590997502ed0ae1fbad2";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compat {
    pub source: Option<Source>,
    #[serde(default)]
    pub dav: Vec<Entry>,
    #[serde(default)]
    pub server: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub repository: String,
    pub commit: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Upstream {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub behaviour: String,
    pub upstream: Upstream,
    pub test: String,
    pub differs: Option<String>,
}

impl Upstream {
    pub fn paths(&self) -> Vec<&str> {
        let raw: Vec<&str> = match self {
            Self::One(path) => vec![path.as_str()],
            Self::Many(paths) => paths.iter().map(String::as_str).collect(),
        };
        raw.into_iter()
            .flat_map(split_outside_parentheses)
            .map(|part| part.split(" (").next().unwrap_or(part).trim())
            .filter(|part| !part.is_empty())
            .collect()
    }
}

fn split_outside_parentheses(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0usize, 0);
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => {
                parts.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

pub fn parse(text: &str) -> Result<Compat> {
    text::toml(PATH, text).map_err(|e| Error::new(format!("{e}; allowed: [source] repository, commit; [[dav]] and [[server]] behaviour, upstream, test, differs")))
}

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let Some(text) = repo.read(PATH)? else {
        findings.skip(format!("{PATH} does not exist yet"));
        return Ok(findings);
    };
    let compat = parse(&text)?;
    findings.scanned = 1;
    let at = |needle: &str| line_with(&text, needle);
    match &compat.source {
        Some(source) => check_source(source, &at, &mut findings),
        None => findings.add(
            PATH,
            1,
            "the [source] table is missing, so the upstream version is not pinned",
            format!("add `[source]` with `repository = \"{REPOSITORY}\"` and `commit = \"{PINNED_COMMIT}\"` at the top of the file."),
        ),
    }
    for (kind, entries) in [("dav", &compat.dav), ("server", &compat.server)] {
        for entry in entries {
            check_entry(repo, kind, entry, &at, &mut findings)?;
        }
    }
    if compat.dav.is_empty() && compat.server.is_empty() {
        findings.warn("no [[dav]] or [[server]] entries recorded yet");
    }
    Ok(findings)
}

fn check_source(source: &Source, at: &dyn Fn(&str) -> usize, findings: &mut Findings) {
    if source.repository != REPOSITORY {
        findings.add(
            PATH,
            at("repository"),
            format!(
                "[source] repository is `{}`, expected `{REPOSITORY}`",
                source.repository
            ),
            format!("set repository = \"{REPOSITORY}\"."),
        );
    }
    if source.commit != PINNED_COMMIT {
        findings.add(
            PATH,
            at("commit"),
            format!("[source] commit `{}` is not the pinned upstream commit", source.commit),
            format!("set commit = \"{PINNED_COMMIT}\" (the full 40-character hash). To move the pin, review `cargo xtask nextcloud-drift`, re-verify the recorded behaviour, then change PINNED_COMMIT in xtask/src/checks/compat.rs together with this file."),
        );
    }
}

fn check_entry(
    repo: &Repo,
    kind: &str,
    entry: &Entry,
    at: &dyn Fn(&str) -> usize,
    findings: &mut Findings,
) -> Result<()> {
    let line = at(&entry.behaviour);
    let label = format!("[[{kind}]] `{}`", entry.behaviour);
    let paths = entry.upstream.paths();
    if entry.behaviour.trim().is_empty() {
        findings.add(
            PATH,
            line,
            format!("a [[{kind}]] entry has an empty behaviour"),
            "describe the behaviour the Nextcloud clients rely on.",
        );
    }
    if paths.is_empty()
        || paths
            .iter()
            .any(|p| p.trim().is_empty() || p.starts_with('/') || p.contains(".."))
    {
        findings.add(
            PATH,
            line,
            format!("{label} lacks a valid upstream path"),
            format!("set upstream to the file(s) in {REPOSITORY} that define the behaviour, relative to the repository root, such as \"apps/dav/lib/Connector/Sabre/File.php\"."),
        );
    }
    if entry.differs.as_ref().is_some_and(|d| d.trim().is_empty()) {
        findings.add(
            PATH,
            line,
            format!("{label} has an empty `differs`"),
            "state how we deliberately differ from upstream, or remove the key.",
        );
    }
    if let Some(problem) = tests_ref::problem(repo, &entry.test)? {
        findings.add(
            PATH,
            line,
            format!("{label}: {problem}"),
            "name the test that proves we behave like upstream, as `path/to/file.rs::test_name`.",
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn file(commit: &str, entry: &str) -> String {
        format!("[source]\nrepository = \"nextcloud/server\"\ncommit = \"{commit}\"\n{entry}")
    }

    const GOOD: &str = "[[dav]]\nbehaviour = \"PROPFIND lists children\"\nupstream = \"apps/dav/lib/Connector/Sabre/Directory.php\"\ntest = \"crates/nextcloud/tests/a.rs::propfind_lists\"\n";

    fn run_with(text: &str) -> Findings {
        let dir = fixture(&[
            (PATH, text),
            (
                "crates/nextcloud/tests/a.rs",
                "#[tokio::test]\nasync fn propfind_lists() {}\n",
            ),
        ]);
        run(&Repo::new(dir.path())).unwrap()
    }

    #[test]
    fn pinned_source_and_complete_entries_pass() {
        let findings = run_with(&file(PINNED_COMMIT, GOOD));
        assert!(!findings.failed(), "{:?}", findings.violations);
    }

    #[test]
    fn wrong_commit_missing_upstream_and_missing_test_fail() {
        let entry = "[[server]]\nbehaviour = \"status.php\"\nupstream = []\ntest = \"crates/nextcloud/tests/a.rs::gone\"\n";
        let findings = run_with(&file("4c37b91", entry));
        let problems: Vec<&str> = findings
            .violations
            .iter()
            .map(|v| v.problem.as_str())
            .collect();
        assert!(problems.iter().any(|p| p.contains("not the pinned")));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("lacks a valid upstream"))
        );
        assert!(problems.iter().any(|p| p.contains("no function `gone`")));
    }

    #[test]
    fn upstream_lists_and_differs_are_accepted() {
        let entry = "[[dav]]\nbehaviour = \"b\"\nupstream = [\"a.php\", \"b.php\"]\ntest = \"crates/nextcloud/tests/a.rs::propfind_lists\"\ndiffers = \"we skip locking\"\n";
        assert!(!run_with(&file(PINNED_COMMIT, entry)).failed());
    }

    #[test]
    fn semicolon_lists_and_annotations_are_split_into_paths() {
        let entry = "[[dav]]\nbehaviour = \"b\"\nupstream = \"a.php; build/x.feature (Unauthenticated call; renamed ... twice)\"\ntest = \"crates/nextcloud/tests/a.rs::propfind_lists\"\n";
        assert!(!run_with(&file(PINNED_COMMIT, entry)).failed());
        let parsed = parse(&file(PINNED_COMMIT, entry)).unwrap();
        assert_eq!(parsed.dav[0].upstream.paths(), ["a.php", "build/x.feature"]);
    }

    #[test]
    fn a_missing_source_table_is_a_violation_with_the_fix() {
        let findings = run_with(GOOD);
        assert!(findings.violations[0].fix.contains(PINNED_COMMIT));
    }

    #[test]
    fn missing_file_is_skipped_and_unknown_keys_are_errors() {
        let dir = fixture(&[]);
        assert_eq!(run(&Repo::new(dir.path())).unwrap().skipped.len(), 1);
        assert!(parse(&file(PINNED_COMMIT, "[[dav]]\nbogus = 1\n")).is_err());
    }
}
