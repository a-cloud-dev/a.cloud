use crate::ci::env::Env;
use crate::ci::plan::{Group, SELECTABLE};
use std::process::Stdio;

const CLASSIFIER: &str = ".github/scripts/ci-paths.py";

#[derive(Debug, PartialEq, Eq)]
pub struct Selection {
    pub groups: Vec<Group>,
    pub reason: String,
}

fn everything(reason: impl Into<String>) -> Selection {
    Selection {
        groups: SELECTABLE.to_vec(),
        reason: reason.into(),
    }
}

pub fn parse(output: &str) -> Option<Vec<Group>> {
    let mut seen = 0;
    let mut groups = Vec::new();
    for line in output.lines() {
        let (name, value) = line.split_once('=')?;
        let group = SELECTABLE.into_iter().find(|g| g.name() == name)?;
        seen += 1;
        match value {
            "true" => groups.push(group),
            "false" => {}
            _ => return None,
        }
    }
    (seen == SELECTABLE.len()).then_some(groups)
}

pub fn changed(env: &Env, base: &str) -> Selection {
    let commit = |name: &str| {
        let spec = format!("{name}^{{commit}}");
        env.output_line("git", &["rev-parse", "--verify", "--quiet", &spec])
    };
    let (Some(base_sha), Some(head)) = (commit(base), commit("HEAD")) else {
        return everything(format!("`{base}` is not a commit"));
    };
    let unchanged = env
        .command("git")
        .args(["diff", "--quiet", &base_sha, "--", CLASSIFIER])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !unchanged {
        return everything(format!("{CLASSIFIER} differs from {base}"));
    }
    let output = env
        .command("python3")
        .arg(CLASSIFIER)
        .env("EVENT_NAME", "pull_request")
        .env("BASE_SHA", &base_sha)
        .env("HEAD_SHA", &head)
        .env("CI_PATHS_WORKTREE", "1")
        .output();
    let groups = output
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| parse(&String::from_utf8_lossy(&o.stdout)));
    match groups {
        Some(groups) => Selection {
            groups,
            reason: format!("diff against {base} ({base_sha}) and the working tree"),
        },
        None => everything("the path classifier gave no usable answer"),
    }
}

pub fn all() -> Selection {
    everything("no --changed given")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    #[test]
    fn a_complete_classifier_answer_is_read() {
        let answer = "app=true\neditor=false\nengines=false\npages=true\nwasm=false\n";
        assert_eq!(parse(answer).unwrap(), [Group::App, Group::Pages]);
    }

    #[test]
    fn an_incomplete_or_odd_answer_is_rejected() {
        assert!(parse("app=true\n").is_none());
        assert!(parse("app=yes\neditor=false\nengines=false\npages=true\nwasm=false\n").is_none());
        assert!(parse("").is_none());
    }

    #[test]
    fn an_unknown_base_selects_everything() {
        let dir = fixture(&[]);
        let selection = changed(&Env::new(dir.path()), "no/such/ref");
        assert_eq!(selection.groups, SELECTABLE);
    }
}
