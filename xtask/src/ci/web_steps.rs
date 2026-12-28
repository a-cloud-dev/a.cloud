use crate::ci::plan::{Group, Lane, SELF, STEP, Split, Step};
use crate::ci::tools::Tool;

const WEB: &[Group] = &[Group::App, Group::Pages];
const APP: &[Group] = &[Group::App];
const INSTALLED: &[&str] = &["web install"];
const WEB_PACKAGE: Option<&str> = Some("server/package.json");
const PNPM: &[Tool] = &[Tool::Node, Tool::Pnpm];
pub const BROWSER_SERVER: &str = "browser server";
pub const BROWSER_PLUGIN: &str = "browser plugin";
pub const BROWSER_FIXTURES: &str = "browser fixtures";

const MAIN_SUITE: Step = Step {
    groups: APP,
    program: "pnpm",
    lane: Some(Lane::Root),
    needs: &[
        "web build",
        "web gallery",
        "web plugins",
        BROWSER_SERVER,
        BROWSER_FIXTURES,
        BROWSER_PLUGIN,
    ],
    file: WEB_PACKAGE,
    split: Some(Split::Browser),
    runs_sandboxed_children: true,
    ..STEP
};
const APP_PAGES: Step = Step {
    groups: APP,
    program: "pnpm",
    lane: Some(Lane::AppPages),
    needs: &["web build", "web plugins"],
    file: WEB_PACKAGE,
    split: Some(Split::Browser),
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
        name: "web gallery",
        groups: APP,
        program: "pnpm",
        args: &["--dir", "server", "run", "build:gallery"],
        needs: INSTALLED,
        after: &["web build"],
        tools: PNPM,
        file: WEB_PACKAGE,
        ..STEP
    },
    Step {
        name: "web plugins",
        groups: APP,
        program: "pnpm",
        args: &["--dir", "server", "run", "build:plugins"],
        needs: INSTALLED,
        after: &["web gallery"],
        tools: PNPM,
        file: WEB_PACKAGE,
        ..STEP
    },
    Step {
        name: BROWSER_SERVER,
        groups: APP,
        args: &[
            "build",
            "--locked",
            "-p",
            "acloud",
            "-p",
            "acloud-render",
            "-p",
            "acloud-extract",
            "-p",
            "acloud-runtime",
        ],
        lane: Some(Lane::Root),
        after: &["test"],
        ..STEP
    },
    Step {
        name: BROWSER_FIXTURES,
        groups: APP,
        args: &[
            "test", "--locked", "-p", "acloud", "--test", "suite", "--no-run",
        ],
        lane: Some(Lane::Root),
        after: &["test"],
        tools: &[Tool::WasmTarget],
        ..STEP
    },
    Step {
        name: BROWSER_PLUGIN,
        groups: APP,
        program: "pnpm",
        args: &["--dir", "server", "run", "build:probe"],
        lane: Some(Lane::Root),
        needs: INSTALLED,
        after: &["test"],
        tools: &[Tool::Node, Tool::Pnpm, Tool::WasmTarget],
        file: WEB_PACKAGE,
        ..STEP
    },
    Step {
        name: "browser suite chromium",
        args: &[
            "--dir",
            "server",
            "exec",
            "playwright",
            "test",
            "--project=chromium",
            "--output=test-results/chromium",
        ],
        tools: &[
            Tool::Node,
            Tool::Pnpm,
            Tool::Chromium,
            Tool::Database,
            Tool::WasmTarget,
        ],
        ..MAIN_SUITE
    },
    Step {
        name: "browser suite firefox",
        args: &[
            "--dir",
            "server",
            "exec",
            "playwright",
            "test",
            "--project=firefox",
            "--output=test-results/firefox",
        ],
        tools: &[
            Tool::Node,
            Tool::Pnpm,
            Tool::Firefox,
            Tool::Database,
            Tool::WasmTarget,
        ],
        ..MAIN_SUITE
    },
    Step {
        name: "browser suite webkit",
        args: &[
            "--dir",
            "server",
            "exec",
            "playwright",
            "test",
            "--project=webkit",
            "--output=test-results/webkit",
        ],
        tools: &[
            Tool::Node,
            Tool::Pnpm,
            Tool::Webkit,
            Tool::Database,
            Tool::WasmTarget,
        ],
        ..MAIN_SUITE
    },
    Step {
        name: "app pages chromium",
        args: &[
            "--dir",
            "server",
            "exec",
            "playwright",
            "test",
            "--config=playwright.plugins.config.ts",
            "--project=chromium",
            "--output=test-results/app-pages-chromium",
        ],
        tools: &[Tool::Node, Tool::Pnpm, Tool::Chromium],
        ..APP_PAGES
    },
    Step {
        name: "app pages firefox",
        args: &[
            "--dir",
            "server",
            "exec",
            "playwright",
            "test",
            "--config=playwright.plugins.config.ts",
            "--project=firefox",
            "--output=test-results/app-pages-firefox",
        ],
        tools: &[Tool::Node, Tool::Pnpm, Tool::Firefox],
        ..APP_PAGES
    },
    Step {
        name: "app pages webkit",
        args: &[
            "--dir",
            "server",
            "exec",
            "playwright",
            "test",
            "--config=playwright.plugins.config.ts",
            "--project=webkit",
            "--output=test-results/app-pages-webkit",
        ],
        tools: &[Tool::Node, Tool::Pnpm, Tool::Webkit],
        ..APP_PAGES
    },
    Step {
        name: "verify",
        groups: APP,
        program: SELF,
        args: &["verify"],
        ..STEP
    },
    Step {
        name: "site",
        groups: &[Group::Pages],
        program: SELF,
        args: &["site"],
        ..STEP
    },
    Step {
        name: "pages",
        groups: &[Group::Pages],
        program: "node",
        args: &["scripts/check-site.mjs"],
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
        needs: &["web install", "site"],
        tools: &[Tool::Node, Tool::Chromium],
        ..STEP
    },
];
