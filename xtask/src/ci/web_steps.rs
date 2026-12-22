use crate::ci::plan::{Group, Lane, SELF, STEP, Step};
use crate::ci::tools::Tool;

const WEB: &[Group] = &[Group::App, Group::Wasm, Group::Pages];
const APP: &[Group] = &[Group::App];
const WASM: &[Group] = &[Group::Wasm];
const INSTALLED: &[&str] = &["web install"];
const WEB_PACKAGE: Option<&str> = Some("server/package.json");
const PNPM: &[Tool] = &[Tool::Node, Tool::Pnpm];
const GLUE_TOOLS: &[Tool] = &[Tool::WasmTarget, Tool::WasmBindgen, Tool::WasmOpt];
const GLUE_SCRIPT: &[&str] = &["crates/editor/wasm/build.sh", "{root}/target/ci/glue"];

const GLUE: Step = Step {
    groups: WASM,
    program: "sh",
    args: GLUE_SCRIPT,
    lane: Some(Lane::Editor),
    needs: &["plugins"],
    tools: GLUE_TOOLS,
    ..STEP
};

pub const STEPS: &[Step] = &[
    Step {
        name: "web install",
        groups: WEB,
        program: "pnpm",
        args: &["--dir", "server", "install", "--frozen-lockfile"],
        tools: PNPM,
        file: WEB_PACKAGE,
        ..STEP
    },
    Step {
        name: "web lint",
        groups: APP,
        program: "pnpm",
        args: &[
            "--dir",
            "server",
            "exec",
            "eslint",
            ".",
            "--max-warnings",
            "0",
        ],
        needs: INSTALLED,
        after: &["plugins"],
        tools: PNPM,
        file: WEB_PACKAGE,
        ..STEP
    },
    Step {
        name: "web typecheck",
        groups: APP,
        program: "pnpm",
        args: &["--dir", "server", "run", "typecheck"],
        needs: INSTALLED,
        after: &["plugins"],
        tools: PNPM,
        file: WEB_PACKAGE,
        ..STEP
    },
    Step {
        name: "web test",
        groups: APP,
        program: "pnpm",
        args: &["--dir", "server", "run", "test"],
        needs: INSTALLED,
        after: &["plugins"],
        tools: PNPM,
        file: WEB_PACKAGE,
        ..STEP
    },
    Step {
        name: "web build",
        groups: APP,
        program: "pnpm",
        args: &["--dir", "server", "run", "build"],
        needs: INSTALLED,
        after: &["plugins", "test"],
        tools: PNPM,
        file: WEB_PACKAGE,
        ..STEP
    },
    Step {
        name: "verify",
        groups: APP,
        program: SELF,
        args: &["verify"],
        after: &["plugins"],
        ..STEP
    },
    Step {
        name: "glue document",
        env: &[("KIND", "document")],
        ..GLUE
    },
    Step {
        name: "glue spreadsheet",
        env: &[("KIND", "spreadsheet")],
        ..GLUE
    },
    Step {
        name: "glue presentation",
        env: &[("KIND", "presentation")],
        ..GLUE
    },
    Step {
        name: "glue pdf",
        env: &[("KIND", "pdf")],
        ..GLUE
    },
    Step {
        name: "wasm modules",
        groups: WASM,
        program: "sh",
        args: &[
            "-c",
            "mkdir -p server/resources/js/generated/editor && cp -R target/ci/glue/. server/resources/js/generated/editor/",
        ],
        needs: &[
            "glue document",
            "glue spreadsheet",
            "glue presentation",
            "glue pdf",
        ],
        after: &["web lint", "web typecheck", "web test", "web build"],
        ..STEP
    },
    Step {
        name: "wasm tests",
        groups: WASM,
        program: "pnpm",
        args: &["--dir", "server", "run", "test:wasm"],
        needs: &["web install", "wasm modules"],
        tools: PNPM,
        ..STEP
    },
    Step {
        name: "pages",
        groups: &[Group::Pages],
        program: "node",
        args: &["scripts/check-public-catalog.mjs"],
        env: &[
            (
                "PLAYWRIGHT_MODULE",
                "../server/node_modules/@playwright/test/index.mjs",
            ),
            (
                "AXE_MODULE",
                "../server/node_modules/@axe-core/playwright/dist/index.mjs",
            ),
        ],
        needs: INSTALLED,
        tools: &[Tool::Node, Tool::Chromium],
        ..STEP
    },
];
