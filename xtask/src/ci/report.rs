use crate::ci::container;
use crate::ci::env::Env;
use crate::ci::schedule::{Outcome, Status};
use crate::error::{Error, Result};
use std::collections::BTreeMap;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, serde::Serialize)]
pub struct Source {
    pub commit: Option<String>,
    pub dirty: bool,
}

impl Source {
    pub fn read(env: &Env) -> Self {
        let commit = env.output_line("git", &["rev-parse", "HEAD"]);
        let dirty = env
            .command("git")
            .args(["status", "--porcelain"])
            .output()
            .map_or(true, |o| !o.status.success() || !o.stdout.is_empty());
        Self { commit, dirty }
    }

    pub fn combined(self, later: Self) -> Self {
        let moved = self.commit != later.commit;
        Self {
            commit: later.commit,
            dirty: self.dirty || later.dirty || moved,
        }
    }
}

#[derive(Debug, serde::Serialize)]
pub struct Report {
    #[serde(flatten)]
    pub source: Source,
    pub finished_unix: u64,
    pub selection: String,
    pub landlock: bool,
    pub container_source: Option<String>,
    pub groups: Vec<&'static str>,
    pub tools: BTreeMap<&'static str, Option<String>>,
    pub passed: bool,
    pub seconds: f32,
    pub steps: Vec<Outcome>,
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

pub fn passed(outcomes: &[Outcome]) -> bool {
    !outcomes.iter().any(|o| o.status.is_failure())
}

pub fn summarize(outcomes: &[Outcome], out: &mut impl Write) -> Result<()> {
    writeln!(out)?;
    for outcome in outcomes {
        let detail = outcome
            .detail
            .as_deref()
            .filter(|text| !text.is_empty())
            .map(|text| format!("  {}", text.replace('\n', "; ")))
            .unwrap_or_default();
        writeln!(
            out,
            "{:<11} {:<28} {:>8.1}s{detail}",
            outcome.status.label(),
            outcome.name,
            outcome.seconds
        )?;
    }
    let count = |status| outcomes.iter().filter(|o| o.status == status).count();
    writeln!(
        out,
        "ci: {} ({} passed, {} failed, {} blocked, {} NOT COVERED)",
        if passed(outcomes) { "passed" } else { "FAILED" },
        count(Status::Passed),
        count(Status::Failed),
        count(Status::Blocked),
        count(Status::NotCovered)
    )?;
    Ok(())
}

#[derive(serde::Deserialize)]
struct Inner {
    steps: Vec<Outcome>,
}

pub fn from_container(env: &Env) -> Vec<Outcome> {
    let path = env.root.join(container::REPORT_DIR).join("report.json");
    let inner = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<Inner>(&text).ok());
    let Some(inner) = inner else {
        return vec![Outcome::without_run(
            "linux report",
            Status::Failed,
            format!("{}/report.json is missing", container::REPORT_DIR),
        )];
    };
    inner
        .steps
        .into_iter()
        .map(|step| Outcome {
            name: format!("linux: {}", step.name),
            log: step
                .log
                .map(|log| log.replacen("target/ci", container::REPORT_DIR, 1)),
            ..step
        })
        .collect()
}

pub fn write(env: &Env, report: &Report) -> Result<()> {
    let path = env.root.join("target/ci/report.json");
    let text = serde_json::to_string_pretty(report).map_err(|e| Error::new(e.to_string()))?;
    std::fs::write(&path, text).map_err(|e| Error::io(&path, &e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(status: Status) -> Outcome {
        Outcome::without_run("x", status, "because")
    }

    #[test]
    fn uncovered_steps_do_not_fail_and_are_never_counted_as_passed() {
        let outcomes = [outcome(Status::Passed), outcome(Status::NotCovered)];
        assert!(passed(&outcomes));
        let mut out = Vec::new();
        summarize(&outcomes, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("ci: passed (1 passed, 0 failed, 0 blocked, 1 NOT COVERED)"));
    }

    #[test]
    fn failed_and_blocked_steps_fail_the_run() {
        assert!(!passed(&[outcome(Status::Failed)]));
        assert!(!passed(&[outcome(Status::Blocked)]));
    }

    #[test]
    fn a_commit_that_moves_during_the_run_marks_it_dirty() {
        let at = |commit: &str| Source {
            commit: Some(commit.to_owned()),
            dirty: false,
        };
        assert!(at("a").combined(at("b")).dirty);
        assert!(!at("a").combined(at("a")).dirty);
    }
}
