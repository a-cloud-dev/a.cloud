use crate::ci::plan::{Group, Lane, SELF, STEP, Step};
use crate::ci::tools::Tool;

const APP: &[Group] = &[Group::App];
const ROOT: Option<Lane> = Some(Lane::Root);
const DENY: Option<Lane> = Some(Lane::Deny);

pub const STEPS: &[Step] = &[
    Step {
        name: "ci path rules",
        groups: &[Group::Always],
        program: "python3",
        args: &[".github/scripts/test-ci-paths.py"],
        tools: &[Tool::Python],
        ..STEP
    },
    Step {
        name: "pr title",
        groups: &[Group::Always],
        program: SELF,
        args: &["pr-title"],
        ..STEP
    },
    Step {
        name: "fmt",
        groups: APP,
        args: &["fmt", "--all", "--check"],
        ..STEP
    },
    Step {
        name: "plugin cli test",
        groups: APP,
        args: &[
            "test",
            "--locked",
            "-p",
            "acloud-plugins",
            "--no-default-features",
        ],
        lane: ROOT,
        ..STEP
    },
    Step {
        name: "plugin cli dependencies",
        groups: APP,
        program: SELF,
        args: &["plugin-deps"],
        lane: ROOT,
        ..STEP
    },
    Step {
        name: "clippy",
        groups: APP,
        args: &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        lane: ROOT,
        ..STEP
    },
    Step {
        name: "test",
        groups: APP,
        args: &["test", "--workspace", "--no-fail-fast"],
        lane: ROOT,
        tools: &[Tool::WasmTarget, Tool::Database],
        runs_sandboxed_children: true,
        ..STEP
    },
    Step {
        name: "hop regression",
        groups: APP,
        args: &[
            "test",
            "--release",
            "-p",
            "acloud-runtime",
            "--test",
            "suite",
            "hop_regression",
            "--",
            "--include-ignored",
            "--nocapture",
        ],
        lane: ROOT,
        after: &["test"],
        tools: &[Tool::WasmTarget],
        ..STEP
    },
    Step {
        name: "deny",
        groups: APP,
        args: &["deny", "check"],
        lane: DENY,
        tools: &[Tool::CargoDeny],
        file: Some("deny.toml"),
        ..STEP
    },
];
