use crate::ci::plan::{Group, SELF, STEP, Step};
use crate::ci::tools::Tool;

const WEB: &[Group] = &[Group::App, Group::Pages];
const APP: &[Group] = &[Group::App];
const INSTALLED: &[&str] = &["web install"];
const WEB_PACKAGE: Option<&str> = Some("server/package.json");
const PNPM: &[Tool] = &[Tool::Node, Tool::Pnpm];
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
        after: &["test"],
        tools: PNPM,
        file: WEB_PACKAGE,
        ..STEP
    },
    Step {
        name: "verify",
        groups: APP,
        program: SELF,
        args: &["verify"],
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
