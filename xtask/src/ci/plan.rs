use crate::ci::tools::Tool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Always,
    App,
    Editor,
    Engines,
    Wasm,
    Pages,
}

pub const SELECTABLE: [Group; 5] = [
    Group::App,
    Group::Editor,
    Group::Engines,
    Group::Wasm,
    Group::Pages,
];

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::App => "app",
            Self::Editor => "editor",
            Self::Engines => "engines",
            Self::Wasm => "wasm",
            Self::Pages => "pages",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Root,
    Editor,
    Engines,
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
    pub feature: Option<(&'static str, &'static str)>,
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
    feature: None,
};

pub const SELF: &str = "xtask";

pub const LINUX_STEP: Step = Step {
    name: "linux",
    groups: &[Group::App, Group::Editor, Group::Engines],
    program: SELF,
    args: &["ci-linux"],
    tools: &[Tool::Docker],
    ..STEP
};

const SHARED_WITH_HOST: &str = "plugins";

pub fn runs_in_container(step: &Step) -> bool {
    step.program == "cargo"
        || [SHARED_WITH_HOST, "plugin cli dependencies", "verify"].contains(&step.name)
}

pub fn on_host_beside_container(step: &Step) -> bool {
    step.name == SHARED_WITH_HOST || !runs_in_container(step)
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
        let editor = names(&[Group::Editor]);
        assert!(editor.contains(&"editor deny") && editor.contains(&"plugins"));
        assert!(!editor.contains(&"test") && !editor.contains(&"web install"));
        let pages = names(&[Group::Pages]);
        assert!(pages.contains(&"web install") && pages.contains(&"pages"));
        assert!(!pages.contains(&"plugins"));
        let engines = names(&[Group::Engines]);
        assert!(engines.contains(&"wasm size") && engines.contains(&"engines pdf test"));
        assert!(names(&[Group::Wasm]).contains(&"glue pdf"));
    }

    #[test]
    fn the_container_takes_the_rust_steps_and_the_host_keeps_web_and_wasm() {
        let both: Vec<&str> = all()
            .filter(|s| runs_in_container(s) && on_host_beside_container(s))
            .map(|s| s.name)
            .collect();
        assert_eq!(both, ["plugins"]);
        for name in [
            "test",
            "clippy",
            "deny",
            "verify",
            "editor test",
            "engines pdf test",
        ] {
            assert!(
                all().any(|s| s.name == name && runs_in_container(s)),
                "{name}"
            );
        }
        for name in [
            "web build",
            "glue pdf",
            "wasm size",
            "wasm tests",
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
    fn eslint_runs_with_zero_allowed_warnings() {
        let lint = all().find(|s| s.name == "web lint").unwrap();
        assert!(lint.args.join(" ").contains("--max-warnings 0"));
    }

    #[test]
    fn every_cargo_build_step_holds_the_lane_of_its_target_directory() {
        for step in all().filter(|step| step.program == "cargo") {
            let verb = step.args.first().copied().unwrap_or("");
            if matches!(verb, "clippy" | "test" | "build" | "tree") {
                assert!(step.lane.is_some(), "{}", step.name);
            }
        }
    }
}
