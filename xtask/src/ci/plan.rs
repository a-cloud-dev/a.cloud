use crate::ci::tools::Tool;
use crate::ci::web_steps::{BROWSER_FIXTURES, BROWSER_SERVER};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Always,
    App,
    Pages,
}

pub const SELECTABLE: [Group; 2] = [Group::App, Group::Pages];

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::App => "app",
            Self::Pages => "pages",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Root,
    Deny,
}

#[derive(Debug)]
pub struct Step {
    pub name: &'static str,
    pub groups: &'static [Group],
    pub program: &'static str,
    pub args: &'static [&'static str],
    pub env: &'static [(&'static str, &'static str)],
    pub lane: Option<Lane>,
    pub needs: &'static [&'static str],
    pub after: &'static [&'static str],
    pub tools: &'static [Tool],
    pub file: Option<&'static str>,
    pub linux_only: bool,
    pub runs_sandboxed_children: bool,
}

pub const STEP: Step = Step {
    name: "",
    groups: &[],
    program: "cargo",
    args: &[],
    env: &[],
    lane: None,
    needs: &[],
    after: &[],
    tools: &[],
    file: None,
    linux_only: false,
    runs_sandboxed_children: false,
};

pub const SELF: &str = "xtask";

pub const LINUX_STEP: Step = Step {
    name: "linux",
    groups: &[Group::App],
    program: SELF,
    args: &["ci-linux"],
    tools: &[Tool::Docker],
    ..STEP
};

pub fn runs_in_container(step: &Step) -> bool {
    if [BROWSER_SERVER, BROWSER_FIXTURES].contains(&step.name) {
        return false;
    }
    step.program == "cargo" || ["plugin cli dependencies", "verify"].contains(&step.name)
}

pub fn all() -> impl Iterator<Item = &'static Step> {
    crate::ci::rust_steps::STEPS
        .iter()
        .chain(crate::ci::web_steps::STEPS)
}

pub fn select(groups: &[Group]) -> Vec<&'static Step> {
    all()
        .filter(|step| {
            step.groups
                .iter()
                .any(|group| *group == Group::Always || groups.contains(group))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(groups: &[Group]) -> Vec<&'static str> {
        select(groups).iter().map(|step| step.name).collect()
    }

    #[test]
    fn step_names_are_unique_and_every_dependency_exists() {
        let all_names: Vec<&str> = all().map(|step| step.name).collect();
        let mut unique = all_names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), all_names.len());
        for step in all() {
            for name in step.needs.iter().chain(step.after) {
                assert!(all_names.contains(name), "{}: {name}", step.name);
            }
        }
    }

    #[test]
    fn a_documentation_change_runs_only_the_policy_checks() {
        assert_eq!(names(&[]), ["ci path rules", "pr title"]);
    }

    #[test]
    fn groups_select_their_own_steps() {
        let app = names(&[Group::App]);
        assert!(app.contains(&"test") && !app.contains(&"pages"));
        let pages = names(&[Group::Pages]);
        assert!(pages.contains(&"web install") && pages.contains(&"pages"));
        assert!(!pages.contains(&"test"));
    }

    #[test]
    fn the_container_takes_the_rust_steps_and_the_host_keeps_the_web() {
        for name in ["test", "clippy", "deny", "verify"] {
            assert!(
                all().any(|s| s.name == name && runs_in_container(s)),
                "{name}"
            );
        }
        for name in [
            "web build",
            "browser server",
            "browser fixtures",
            "browser suite",
            "pages",
            "pr title",
        ] {
            assert!(
                all().any(|s| s.name == name && !runs_in_container(s)),
                "{name}"
            );
        }
    }

    #[test]
    fn an_app_change_runs_the_whole_browser_suite_in_both_browsers() {
        let suite = select(&[Group::App])
            .into_iter()
            .find(|step| step.name == "browser suite")
            .unwrap();
        assert_eq!(
            suite.args,
            ["--dir", "server", "exec", "playwright", "test"]
        );
        assert!(suite.tools.contains(&Tool::Chromium) && suite.tools.contains(&Tool::Firefox));
    }

    #[test]
    fn eslint_runs_with_zero_allowed_warnings() {
        let lint = all().find(|s| s.name == "web lint").unwrap();
        assert!(lint.args.join(" ").contains("--max-warnings 0"));
    }

    #[test]
    fn every_cargo_build_step_holds_the_lane_of_its_target_directory() {
        for step in all().filter(|step| step.program == "cargo") {
            let verb = step.args.first().copied().unwrap_or("");
            if matches!(verb, "check" | "clippy" | "test" | "build" | "tree") {
                assert!(step.lane.is_some(), "{}", step.name);
            }
        }
    }
}
