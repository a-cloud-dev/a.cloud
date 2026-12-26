use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;
use crate::text::{self, line_with};

const PACKAGE: &str = "server/package.json";
const ROUTERS: &[&str] = &[
    "react-router",
    "react-router-dom",
    "@tanstack/react-router",
    "wouter",
    "@remix-run/router",
    "next/router",
    "next/navigation",
    "@reach/router",
    "navigo",
];
const CACHES: &[&str] = &[
    "@tanstack/react-query",
    "react-query",
    "swr",
    "@apollo/client",
    "urql",
    "@urql/core",
    "react-fetching-library",
];
const ROUTER_FIX: &str = "navigate with Inertia: <Link href=\"/files\"> and router.visit/router.post from @inertiajs/react; the server decides the page.";
const CACHE_FIX: &str = "read data from the page props the handler passes; after a change do an Inertia visit and let the server send fresh props. No client-side server-state cache.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    if repo.dir_exists("web") {
        findings.add(
            "web",
            1,
            "web/ exists, but the frontend is part of the Laravel app now",
            "move what is still needed into server/resources/js and server/resources/css as Inertia pages and delete web/ yourself; this check only reports.",
        );
    }
    check_package(repo, &mut findings)?;
    Ok(findings)
}

fn matches_module(import: &str, banned: &[&str]) -> bool {
    banned
        .iter()
        .any(|b| import == *b || import.starts_with(&format!("{b}/")))
}

fn check_package(repo: &Repo, findings: &mut Findings) -> Result<()> {
    let Some(text) = repo.read(PACKAGE)? else {
        return Ok(());
    };
    let json: serde_json::Value = text::json(PACKAGE, &text)?;
    findings.scanned += 1;
    for section in ["dependencies", "devDependencies"] {
        let Some(map) = json.get(section).and_then(serde_json::Value::as_object) else {
            continue;
        };
        for name in map.keys() {
            let line = line_with(&text, &format!("\"{name}\""));
            if matches_module(name, ROUTERS) {
                findings.add(
                    PACKAGE,
                    line,
                    format!("client router `{name}` is a dependency"),
                    ROUTER_FIX,
                );
            }
            if matches_module(name, CACHES) {
                findings.add(
                    PACKAGE,
                    line,
                    format!("server-state cache `{name}` is a dependency"),
                    CACHE_FIX,
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{fixture, found};

    fn problems(files: &[(&str, &str)]) -> Vec<String> {
        found(run, files)
            .violations
            .into_iter()
            .map(|v| v.problem)
            .collect()
    }

    #[test]
    fn inertia_dependencies_pass() {
        let found = problems(&[(
            PACKAGE,
            "{\"dependencies\":{\"react\":\"1\",\"@inertiajs/react\":\"2\"}}",
        )]);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn router_and_cache_dependencies_fail() {
        let found = problems(&[(
            PACKAGE,
            "{\"dependencies\":{\"@tanstack/react-query\":\"5\"},\"devDependencies\":{\"wouter\":\"1\"}}",
        )]);
        assert_eq!(found.len(), 2, "{found:?}");
    }

    #[test]
    fn web_directory_is_reported_but_not_touched() {
        let dir = fixture(&[("web/package.json", "{}")]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert_eq!(findings.violations[0].file, "web");
        assert!(dir.path().join("web/package.json").exists());
    }
}
