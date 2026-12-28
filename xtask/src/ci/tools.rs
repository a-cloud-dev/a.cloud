use crate::ci::env::Env;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

const CARGO_DENY: &str = "0.22.3";
const PNPM: &str = "10.6.3";
const NODE_MAJOR: u32 = 24;
const PYTHON: (u32, u32) = (3, 11);
const WASM_TARGET: &str = "wasm32-unknown-unknown";
const BROWSER_PROBE: &str =
    "console.log(require('@playwright/test')[process.argv[1]].executablePath())";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Python,
    Node,
    Pnpm,
    CargoDeny,
    WasmTarget,
    Chromium,
    Firefox,
    Webkit,
    Database,
    Docker,
}

fn numbers(text: &str) -> Vec<u32> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn has_version(found: Option<&str>, wanted: &str) -> bool {
    found.is_some_and(|line| line.split_whitespace().any(|word| word == wanted))
}

pub fn install_hint(tool: Tool, state: &Path) -> String {
    match tool {
        Tool::Python => "brew install python".to_owned(),
        Tool::Node => format!("brew install node (version {NODE_MAJOR} or newer)"),
        Tool::Pnpm => format!("npm install --global pnpm@{PNPM}"),
        Tool::CargoDeny => format!(
            "cargo install --locked --version {CARGO_DENY} --root {} cargo-deny",
            state.join("tools").display()
        ),
        Tool::WasmTarget => format!("rustup target add {WASM_TARGET}"),
        Tool::Chromium => "pnpm --dir server exec playwright install chromium".to_owned(),
        Tool::Firefox => "pnpm --dir server exec playwright install firefox".to_owned(),
        Tool::Webkit => "pnpm --dir server exec playwright install webkit".to_owned(),
        Tool::Docker => {
            "start a Docker engine and point DOCKER_HOST at it, see docs/ci.md".to_owned()
        }
        Tool::Database => "brew install postgresql@17, then cargo xtask ci-db start".to_owned(),
    }
}

fn database_reachable(url: &str) -> bool {
    let Some(rest) = url.split_once("://").map(|(_, rest)| rest) else {
        return false;
    };
    let authority = rest.split(['/', '?']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let address = if host.contains(':') {
        host.to_owned()
    } else {
        format!("{host}:5432")
    };
    address.to_socket_addrs().is_ok_and(|mut found| {
        found.any(|socket| TcpStream::connect_timeout(&socket, Duration::from_secs(2)).is_ok())
    })
}

fn has_browser(env: &Env, override_variable: &str, name: &str) -> bool {
    env.get(override_variable)
        .or_else(|| {
            let mut command = env.command("node");
            command.current_dir(env.root.join("server"));
            let output = command.args(["-e", BROWSER_PROBE, name]).output().ok()?;
            Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
        })
        .is_some_and(|path| Path::new(&path).is_file())
}

fn present(env: &Env, tool: Tool) -> bool {
    let line = |program: &str, args: &[&str]| env.output_line(program, args);
    match tool {
        Tool::Python => line("python3", &["--version"]).is_some_and(
            |text| matches!(numbers(&text)[..], [major, minor, ..] if (major, minor) >= PYTHON),
        ),
        Tool::Node => line("node", &["--version"])
            .is_some_and(|text| numbers(&text).first().is_some_and(|m| *m >= NODE_MAJOR)),
        Tool::Pnpm => has_version(line("pnpm", &["--version"]).as_deref(), PNPM),
        Tool::CargoDeny => {
            has_version(line("cargo", &["deny", "--version"]).as_deref(), CARGO_DENY)
        }
        Tool::WasmTarget => line("rustc", &["--print", "sysroot"]).is_some_and(|sysroot| {
            Path::new(&sysroot)
                .join("lib/rustlib")
                .join(WASM_TARGET)
                .is_dir()
        }),
        Tool::Chromium => has_browser(env, "E2E_CHROMIUM", "chromium"),
        Tool::Firefox => has_browser(env, "E2E_FIREFOX", "firefox"),
        Tool::Webkit => has_browser(env, "E2E_WEBKIT", "webkit"),
        Tool::Docker => line("docker", &["version", "--format", "{{.Server.Version}}"]).is_some(),
        Tool::Database => env
            .get("DATABASE_URL")
            .is_some_and(|url| database_reachable(&url)),
    }
}

pub fn missing(env: &Env, tools: &[Tool]) -> Option<String> {
    let lines: Vec<String> = tools
        .iter()
        .filter(|tool| !present(env, **tool))
        .map(|tool| {
            format!(
                "missing {tool:?}; install: {}",
                install_hint(*tool, &env.state)
            )
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

pub fn versions(env: &Env) -> Vec<(&'static str, Option<String>)> {
    let probes: [(&str, &str, &[&str]); 7] = [
        ("rustc", "rustc", &["--version"]),
        ("cargo", "cargo", &["--version"]),
        ("cargo-deny", "cargo", &["deny", "--version"]),
        ("node", "node", &["--version"]),
        ("pnpm", "pnpm", &["--version"]),
        ("python3", "python3", &["--version"]),
        ("uname", "uname", &["-srm"]),
    ];
    probes
        .into_iter()
        .map(|(name, program, args)| (name, env.output_line(program, args)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_must_match_the_pin_exactly() {
        assert!(has_version(Some("cargo-deny 0.22.3"), CARGO_DENY));
        assert!(!has_version(Some("cargo-deny 0.22.30"), CARGO_DENY));
        assert!(!has_version(None, CARGO_DENY));
    }

    #[test]
    fn a_missing_tool_names_the_exact_install_command() {
        let hint = install_hint(Tool::CargoDeny, Path::new("/state"));
        assert_eq!(
            hint,
            "cargo install --locked --version 0.22.3 --root /state/tools cargo-deny"
        );
    }

    #[test]
    fn a_database_url_without_a_listener_is_not_reachable() {
        assert!(!database_reachable("postgres://acloud@127.0.0.1:1/acloud"));
        assert!(!database_reachable("nonsense"));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(database_reachable(&format!(
            "postgres://acloud@127.0.0.1:{port}/acloud"
        )));
    }
}
