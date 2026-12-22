use crate::ci::plan::{Group, Lane, SELF, STEP, Step};
use crate::ci::tools::Tool;

const NATIVE: &[Group] = &[Group::App, Group::Editor, Group::Engines, Group::Wasm];
const APP: &[Group] = &[Group::App];
const EDITOR: &[Group] = &[Group::Editor];
const ENGINES: &[Group] = &[Group::Engines];
const PLUGINS: &[&str] = &["plugins"];
const ROOT: Option<Lane> = Some(Lane::Root);
const EDIT: Option<Lane> = Some(Lane::Editor);
const ENG: Option<Lane> = Some(Lane::Engines);
const DENY: Option<Lane> = Some(Lane::Deny);
const EDITOR_MANIFEST: Option<&str> = Some("crates/editor/Cargo.toml");
const ENGINES_MANIFEST: Option<&str> = Some("crates/engines/Cargo.toml");
const COMPONENT_RUNTIME: Option<(&str, &str)> = Some(("server/Cargo.toml", "component-runtime"));
const PDF_MANIFEST: Option<&str> = Some("crates/pdf/worker/Cargo.toml");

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
        name: "plugins",
        groups: NATIVE,
        program: "python3",
        args: &["scripts/suite_plugins.py", "--test-fixtures"],
        tools: &[Tool::Python],
        ..STEP
    },
    Step {
        name: "fmt",
        groups: APP,
        args: &["fmt", "--all", "--check"],
        needs: PLUGINS,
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
        needs: PLUGINS,
        ..STEP
    },
    Step {
        name: "plugin cli dependencies",
        groups: APP,
        program: SELF,
        args: &["plugin-deps"],
        lane: ROOT,
        needs: PLUGINS,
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
        needs: PLUGINS,
        ..STEP
    },
    Step {
        name: "test",
        groups: APP,
        args: &[
            "test",
            "--workspace",
            "--exclude",
            "acloud-pdf",
            "--no-fail-fast",
        ],
        lane: ROOT,
        needs: PLUGINS,
        tools: &[Tool::Database],
        runs_sandboxed_children: true,
        ..STEP
    },
    Step {
        name: "component clippy",
        groups: APP,
        args: &[
            "clippy",
            "-p",
            "acloud",
            "--features",
            "component-runtime",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        lane: ROOT,
        needs: PLUGINS,
        tools: &[Tool::WasmTarget],
        feature: COMPONENT_RUNTIME,
        ..STEP
    },
    Step {
        name: "component test",
        groups: APP,
        args: &[
            "test",
            "-p",
            "acloud",
            "--features",
            "component-runtime",
            "--no-fail-fast",
        ],
        lane: ROOT,
        needs: PLUGINS,
        tools: &[Tool::WasmTarget, Tool::Database],
        runs_sandboxed_children: true,
        feature: COMPONENT_RUNTIME,
        ..STEP
    },
    Step {
        name: "tex live",
        groups: APP,
        args: &[
            "test",
            "--locked",
            "-p",
            "acloud-tex-compiler",
            "--test",
            "live",
            "--",
            "--ignored",
        ],
        lane: ROOT,
        needs: PLUGINS,
        linux_only: true,
        tools: &[Tool::Tex],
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
    Step {
        name: "editor fmt",
        groups: EDITOR,
        args: &[
            "fmt",
            "--manifest-path",
            "crates/editor/Cargo.toml",
            "--all",
            "--check",
        ],
        needs: PLUGINS,
        file: EDITOR_MANIFEST,
        ..STEP
    },
    Step {
        name: "editor clippy",
        groups: EDITOR,
        args: &[
            "clippy",
            "--manifest-path",
            "crates/editor/Cargo.toml",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        lane: EDIT,
        needs: PLUGINS,
        file: EDITOR_MANIFEST,
        ..STEP
    },
    Step {
        name: "editor test",
        groups: EDITOR,
        args: &[
            "test",
            "--manifest-path",
            "crates/editor/Cargo.toml",
            "--no-fail-fast",
        ],
        lane: EDIT,
        needs: PLUGINS,
        file: EDITOR_MANIFEST,
        ..STEP
    },
    Step {
        name: "editor deny",
        groups: EDITOR,
        args: &[
            "deny",
            "--manifest-path",
            "crates/editor/Cargo.toml",
            "check",
        ],
        lane: DENY,
        tools: &[Tool::CargoDeny],
        file: EDITOR_MANIFEST,
        ..STEP
    },
    Step {
        name: "engines fmt",
        groups: ENGINES,
        args: &[
            "fmt",
            "--manifest-path",
            "crates/engines/Cargo.toml",
            "--all",
            "--check",
        ],
        needs: PLUGINS,
        file: ENGINES_MANIFEST,
        ..STEP
    },
    Step {
        name: "engines clippy",
        groups: ENGINES,
        args: &[
            "clippy",
            "--manifest-path",
            "crates/engines/Cargo.toml",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        lane: ENG,
        needs: PLUGINS,
        file: ENGINES_MANIFEST,
        ..STEP
    },
    Step {
        name: "engines test",
        groups: ENGINES,
        args: &[
            "test",
            "--manifest-path",
            "crates/engines/Cargo.toml",
            "--no-fail-fast",
        ],
        lane: ENG,
        needs: PLUGINS,
        file: ENGINES_MANIFEST,
        ..STEP
    },
    Step {
        name: "engines deny",
        groups: ENGINES,
        args: &[
            "deny",
            "--manifest-path",
            "crates/engines/Cargo.toml",
            "check",
        ],
        lane: DENY,
        tools: &[Tool::CargoDeny],
        file: ENGINES_MANIFEST,
        ..STEP
    },
    Step {
        name: "engines pdf worker build",
        groups: ENGINES,
        args: &[
            "build",
            "--manifest-path",
            "crates/pdf/worker/Cargo.toml",
            "--target-dir",
            "target",
        ],
        lane: ROOT,
        needs: PLUGINS,
        file: PDF_MANIFEST,
        ..STEP
    },
    Step {
        name: "engines pdf test",
        groups: ENGINES,
        args: &["test", "-p", "acloud-pdf", "--no-fail-fast"],
        lane: ROOT,
        needs: &["plugins", "engines pdf worker build"],
        file: PDF_MANIFEST,
        ..STEP
    },
    Step {
        name: "wasm size",
        groups: ENGINES,
        program: SELF,
        args: &["wasm-size"],
        lane: ENG,
        needs: PLUGINS,
        tools: &[Tool::WasmTarget, Tool::WasmBindgen, Tool::WasmOpt],
        file: ENGINES_MANIFEST,
        ..STEP
    },
];
