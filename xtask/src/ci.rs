use crate::error::Result;
use crate::repo::Repo;
use crate::verify;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

pub struct Step {
    pub name: &'static str,
    pub program: &'static str,
    pub args: &'static [&'static str],
    pub needs: Option<&'static str>,
}

pub const STEPS: &[Step] = &[
    Step {
        name: "fmt",
        program: "cargo",
        args: &["fmt", "--all", "--check"],
        needs: None,
    },
    Step {
        name: "clippy",
        program: "cargo",
        args: &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        needs: None,
    },
    Step {
        name: "test",
        program: "cargo",
        args: &[
            "test",
            "--workspace",
            "--exclude",
            "acloud-pdf",
            "--no-fail-fast",
        ],
        needs: None,
    },
    Step {
        name: "hop regression",
        program: "cargo",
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
        needs: Some("crates/runtime/tests/suite/hop_regression.rs"),
    },
    Step {
        name: "editor fmt",
        program: "cargo",
        args: &[
            "fmt",
            "--manifest-path",
            "crates/editor/Cargo.toml",
            "--all",
            "--check",
        ],
        needs: Some("crates/editor/Cargo.toml"),
    },
    Step {
        name: "editor clippy",
        program: "cargo",
        args: &[
            "clippy",
            "--manifest-path",
            "crates/editor/Cargo.toml",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        needs: Some("crates/editor/Cargo.toml"),
    },
    Step {
        name: "editor test",
        program: "cargo",
        args: &[
            "test",
            "--manifest-path",
            "crates/editor/Cargo.toml",
            "--no-fail-fast",
        ],
        needs: Some("crates/editor/Cargo.toml"),
    },
    Step {
        name: "editor deny",
        program: "cargo",
        args: &[
            "deny",
            "--manifest-path",
            "crates/editor/Cargo.toml",
            "check",
        ],
        needs: Some("crates/editor/Cargo.toml"),
    },
    Step {
        name: "engines fmt",
        program: "cargo",
        args: &[
            "fmt",
            "--manifest-path",
            "crates/engines/Cargo.toml",
            "--all",
            "--check",
        ],
        needs: Some("crates/engines/Cargo.toml"),
    },
    Step {
        name: "engines clippy",
        program: "cargo",
        args: &[
            "clippy",
            "--manifest-path",
            "crates/engines/Cargo.toml",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        needs: Some("crates/engines/Cargo.toml"),
    },
    Step {
        name: "engines test",
        program: "cargo",
        args: &[
            "test",
            "--manifest-path",
            "crates/engines/Cargo.toml",
            "--no-fail-fast",
        ],
        needs: Some("crates/engines/Cargo.toml"),
    },
    Step {
        name: "engines deny",
        program: "cargo",
        args: &[
            "deny",
            "--manifest-path",
            "crates/engines/Cargo.toml",
            "check",
        ],
        needs: Some("crates/engines/Cargo.toml"),
    },
    Step {
        name: "engines pdf worker build",
        program: "cargo",
        args: &[
            "build",
            "--manifest-path",
            "crates/pdf/worker/Cargo.toml",
            "--target-dir",
            "target",
        ],
        needs: Some("crates/pdf/worker/Cargo.toml"),
    },
    Step {
        name: "engines pdf test",
        program: "cargo",
        args: &["test", "-p", "acloud-pdf", "--no-fail-fast"],
        needs: Some("crates/pdf/worker/Cargo.toml"),
    },
    Step {
        name: "deny",
        program: "cargo",
        args: &["deny", "check"],
        needs: Some("deny.toml"),
    },
    Step {
        name: "web install",
        program: "pnpm",
        args: &["--dir", "server", "install", "--frozen-lockfile"],
        needs: Some("server/package.json"),
    },
    Step {
        name: "web lint",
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
        needs: Some("server/package.json"),
    },
    Step {
        name: "web typecheck",
        program: "pnpm",
        args: &["--dir", "server", "run", "typecheck"],
        needs: Some("server/package.json"),
    },
    Step {
        name: "web test",
        program: "pnpm",
        args: &["--dir", "server", "run", "test"],
        needs: Some("server/package.json"),
    },
    Step {
        name: "web build",
        program: "pnpm",
        args: &["--dir", "server", "run", "build"],
        needs: Some("server/package.json"),
    },
];

#[derive(Clone, Copy, Default)]
pub struct Scope {
    pub skip_wasm_size: bool,
    pub skip_engines: bool,
    pub only_engines: bool,
    pub only_editor: bool,
}

fn in_engine_scope(step: &Step) -> bool {
    step.name.starts_with("engines ") || step.name.starts_with("editor ")
}

pub fn run(root: &Path, scope: Scope, out: &mut impl Write) -> Result<bool> {
    let repo = Repo::new(root);
    let chosen: Vec<&Step> = STEPS
        .iter()
        .filter(|step| {
            let engine = in_engine_scope(step);
            if scope.only_editor {
                step.name.starts_with("editor ")
            } else if scope.only_engines {
                step.name.starts_with("engines ")
            } else {
                !(scope.skip_engines && engine)
            }
        })
        .collect();
    let mut results = run_steps(&chosen, root, &repo, out)?;
    if scope.skip_wasm_size || scope.skip_engines || scope.only_editor {
        writeln!(
            out,
            "SKIPPED wasm size: --skip-wasm-size, --skip-engines or --only-editor"
        )?;
    } else {
        writeln!(out, "==> wasm size")?;
        let started = Instant::now();
        let ok = crate::wasm_budget::run_budget(root, out)?;
        results.push(("wasm size", ok, started.elapsed().as_secs_f32()));
    }
    if !scope.only_engines && !scope.only_editor {
        let options = verify::Options {
            only: None,
            strict: false,
        };
        writeln!(out, "==> verify")?;
        let started = Instant::now();
        let verified = verify::run(&repo, &options, out)?;
        results.push(("verify", verified, started.elapsed().as_secs_f32()));
    }
    summarize(&results, out)
}

pub fn run_steps(
    steps: &[&Step],
    root: &Path,
    repo: &Repo,
    out: &mut impl Write,
) -> Result<Vec<(&'static str, bool, f32)>> {
    let mut results = Vec::new();
    for step in steps.iter().copied() {
        if step.needs.is_some_and(|path| !repo.file_exists(path)) {
            writeln!(
                out,
                "SKIPPED {}: {} does not exist yet",
                step.name,
                step.needs.unwrap_or("")
            )?;
            continue;
        }
        if step.args.first() == Some(&"deny") && !cargo_deny_installed() {
            writeln!(
                out,
                "SKIPPED {}: cargo-deny is not installed (cargo install cargo-deny --locked)",
                step.name
            )?;
            continue;
        }
        writeln!(out, "==> {}", step.name)?;
        let started = Instant::now();
        let status = Command::new(step.program)
            .args(step.args)
            .current_dir(root)
            .env("CI", "true")
            .status();
        let ok = status.as_ref().is_ok_and(std::process::ExitStatus::success);
        if let Err(error) = &status {
            writeln!(out, "could not start `{}`: {error}", step.program)?;
        }
        results.push((step.name, ok, started.elapsed().as_secs_f32()));
    }
    Ok(results)
}

fn cargo_deny_installed() -> bool {
    Command::new("cargo")
        .args(["deny", "--version"])
        .output()
        .is_ok_and(|o| o.status.success())
}

fn summarize(results: &[(&'static str, bool, f32)], out: &mut impl Write) -> Result<bool> {
    writeln!(out)?;
    for (name, ok, seconds) in results {
        writeln!(
            out,
            "{} {name} ({seconds:.1}s)",
            if *ok { "ok  " } else { "FAIL" }
        )?;
    }
    let all_ok = results.iter().all(|(_, ok, _)| *ok);
    writeln!(out, "ci: {}", if all_ok { "passed" } else { "FAILED" })?;
    Ok(all_ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    #[test]
    fn eslint_runs_with_zero_allowed_warnings() {
        let lint = STEPS.iter().find(|s| s.name == "web lint").unwrap();
        assert!(lint.args.join(" ").contains("--max-warnings 0"));
    }

    #[test]
    fn steps_report_success_failure_and_skips() {
        let dir = fixture(&[]);
        let steps = [
            Step {
                name: "good",
                program: "true",
                args: &[],
                needs: None,
            },
            Step {
                name: "bad",
                program: "false",
                args: &[],
                needs: None,
            },
            Step {
                name: "later",
                program: "true",
                args: &[],
                needs: Some("server/package.json"),
            },
        ];
        let mut out = Vec::new();
        let results = run_steps(
            &steps.iter().collect::<Vec<_>>(),
            dir.path(),
            &Repo::new(dir.path()),
            &mut out,
        )
        .unwrap();
        let shape: Vec<(&str, bool)> = results.iter().map(|(n, ok, _)| (*n, *ok)).collect();
        assert_eq!(shape, [("good", true), ("bad", false)]);
        assert!(String::from_utf8(out).unwrap().contains("SKIPPED later"));
    }
}
