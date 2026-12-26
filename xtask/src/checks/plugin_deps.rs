use std::process::Command;

use crate::ci::checks::{PLUGIN_TREE, server_dependencies};
use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;

const MANIFEST: &str = "crates/plugins/Cargo.toml";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    if repo.read(MANIFEST)?.is_none() {
        findings.skip(format!("{MANIFEST} does not exist"));
        return Ok(findings);
    }
    let output = Command::new("cargo")
        .args(PLUGIN_TREE)
        .current_dir(repo.root())
        .output()?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        findings.add(MANIFEST, 1, format!("cargo tree failed: {said}"), "");
        return Ok(findings);
    }
    findings.scanned += 1;
    for found in server_dependencies(&String::from_utf8_lossy(&output.stdout)) {
        findings.add(
            MANIFEST,
            1,
            format!("the plugin command line tool pulls in {found}"),
            "keep it behind the `runtime` feature: the SDK builds the tool without it.",
        );
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const WORKSPACE: (&str, &str) = (
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n",
    );
    const SERVER_ONLY: (&str, &str) = (
        "crates/sqlx/Cargo.toml",
        "[package]\nname = \"sqlx\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    const SOURCES: [(&str, &str); 2] = [
        ("crates/sqlx/src/lib.rs", ""),
        ("crates/plugins/src/lib.rs", ""),
    ];

    fn violations(dependency: &str, features: &str) -> usize {
        let manifest = format!(
            "[package]\nname = \"acloud-plugins\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
             {features}\n[dependencies]\nsqlx = {{ path = \"../sqlx\"{dependency} }}\n"
        );
        let lock = "version = 4\n\n[[package]]\nname = \"acloud-plugins\"\nversion = \"0.1.0\"\n\
                    dependencies = [\"sqlx\"]\n\n[[package]]\nname = \"sqlx\"\nversion = \"0.1.0\"\n";
        let dir = fixture(&[
            WORKSPACE,
            SERVER_ONLY,
            SOURCES[0],
            SOURCES[1],
            (MANIFEST, &manifest),
            ("Cargo.lock", lock),
        ]);
        run(&Repo::new(dir.path())).unwrap().violations.len()
    }

    #[test]
    fn a_server_crate_of_the_runtime_feature_only_is_not_in_the_tool() {
        let runtime = "\n[features]\ndefault = [\"runtime\"]\nruntime = [\"dep:sqlx\"]\n";
        assert_eq!(violations(", optional = true", runtime), 0);
    }

    #[test]
    fn a_server_crate_the_tool_always_pulls_in_is_found() {
        assert_eq!(violations("", ""), 1);
    }
}
