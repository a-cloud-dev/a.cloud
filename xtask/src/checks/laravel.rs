mod axum;
mod extractors;
mod handlers;
mod inputs;

use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::paths::{COMPOSITION_FILE, DOCS, HANDLERS_DIR, ROUTES_DIR};
use crate::sources::routes_toml::{self, Route};
use crate::sources::server_routes::{self, Registered};

const AXUM_ALLOWLIST: &[(&str, &str, &str)] = &[];

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let Some(contract) = routes_toml::load(repo)? else {
        findings.skip(format!("{} does not exist", routes_toml::PATH));
        return Ok(findings);
    };
    if !repo.dir_exists("server/src") {
        findings.skip("server/src does not exist yet");
        return Ok(findings);
    }
    let routes = server_routes::registered(repo, &mut findings)?;
    let composition = server_routes::composed(repo, &mut findings)?;
    if !repo.dir_exists(ROUTES_DIR) {
        findings.skip(format!("{ROUTES_DIR} does not exist yet"));
    }
    for route in &contract.routes {
        check_route(
            route,
            &routes,
            &composition,
            repo.dir_exists(ROUTES_DIR),
            &mut findings,
        );
    }
    handlers::check(repo, &routes, &mut findings)?;
    axum::check_composition(&composition, &mut findings);
    axum::check_outside(repo, &mut findings)?;
    extractors::check(repo, &mut findings)?;
    inputs::check(repo, &mut findings)?;
    Ok(findings)
}

fn allowlisted(route: &Route) -> bool {
    AXUM_ALLOWLIST.iter().any(|(m, p, _)| {
        *m == route.method && routes_toml::normalize(p) == routes_toml::normalize(&route.path)
    })
}

fn check_route(
    route: &Route,
    laravel: &[Registered],
    composition: &[Registered],
    routes_dir_exists: bool,
    findings: &mut Findings,
) {
    let found = |regs: &[Registered]| {
        regs.iter()
            .any(|r| server_routes::matches(r, &route.method, &route.path))
    };
    if allowlisted(route) {
        if !found(composition) && !found(laravel) && routes_dir_exists {
            findings.add(
                routes_toml::PATH,
                route.line,
                format!("streaming route {} is registered neither through Laravel's router nor in {COMPOSITION_FILE}", route.key()),
                format!("prefer the Laravel router (`route.{}(\"{}\", ...)` with the LimitBody and Timeout middleware for streams); the allowlist only permits axum in {COMPOSITION_FILE}. Framework docs: {DOCS}", route.method.to_lowercase(), route.path),
            );
        }
        return;
    }
    if routes_dir_exists && !found(laravel) {
        findings.add(
            routes_toml::PATH,
            route.line,
            format!("{} is not registered through Laravel's router in {ROUTES_DIR}/*.rs", route.key()),
            format!("add `route.{}(\"{}\", handlers::<module>::<function>)` to a file in {ROUTES_DIR}; the handler lives in {HANDLERS_DIR}. Framework docs: {DOCS}", route.method.to_lowercase(), route.path),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const TOML: &str = "[pages]\n\"GET /files\" = { page = \"files/Folder\", props = \"\", access = \"session\" }\n[visits]\n\"POST /files/folders\" = { input = \"CreateFolderRequest\", access = \"session\" }\n[streams]\n\"PUT /files\" = { input = \"raw body\", output = \"FileEntry\", access = \"session\" }\n";
    const ROUTES: &str = "use crate::http::handlers::files;\npub fn routes(route: &mut Router) {\n    route.get(\"/files\", files::index);\n    route.post(\"/files/folders\", files::create_folder);\n    route.put(\"/files\", files::upload);\n}\n";
    const COMPOSITION: &str =
        "use axum::Router;\nfn mount() { Router::new().route(\"/remote.php/dav\", any(dav)); }\n";

    fn run_with(files: &[(&str, &str)]) -> Findings {
        let mut all = vec![(routes_toml::PATH, TOML)];
        all.extend_from_slice(files);
        let dir = fixture(&all);
        run(&Repo::new(dir.path())).unwrap()
    }

    #[test]
    fn streams_must_go_through_the_laravel_router() {
        let composition = "fn mount() { Router::new().route(\"/files\", put(upload)); }\n";
        let routes = "use crate::http::handlers::files;\npub fn routes(route: &mut Router) {\n    route.get(\"/files\", files::index);\n    route.post(\"/files/folders\", files::create_folder);\n}\n";
        let findings = run_with(&[
            ("server/src/routes/web.rs", routes),
            (COMPOSITION_FILE, composition),
        ]);
        let problems: Vec<&str> = findings
            .violations
            .iter()
            .map(|v| v.problem.as_str())
            .collect();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("PUT /files is not registered through Laravel"))
        );
        assert!(problems.iter().any(|p| p.contains("axum route /files")));
    }

    #[test]
    fn registered_through_laravel_with_handlers_and_streams_passes() {
        let findings = run_with(&[
            ("server/src/routes/web.rs", ROUTES),
            (COMPOSITION_FILE, COMPOSITION),
        ]);
        assert!(!findings.failed(), "{:?}", findings.violations);
    }

    #[test]
    fn missing_route_names_the_endpoint_and_the_docs() {
        let routes = "use crate::http::handlers::files;\npub fn routes(route: &mut Router) { route.get(\"/files\", files::index); route.put(\"/files\", files::upload); }\n";
        let findings = run_with(&[
            ("server/src/routes/web.rs", routes),
            (COMPOSITION_FILE, COMPOSITION),
        ]);
        assert_eq!(findings.violations.len(), 1);
        assert!(
            findings.violations[0]
                .problem
                .contains("POST /files/folders")
        );
        assert!(findings.violations[0].fix.contains("laravel.com/rust"));
    }

    #[test]
    fn axum_outside_the_composition_file_and_closures_fail() {
        let routes = "use axum::routing::get;\npub fn routes(route: &mut Router) {\n    route.get(\"/files\", async || 1);\n    route.post(\"/files/folders\", files::x);\n}\n";
        let findings = run_with(&[
            ("server/src/routes/web.rs", routes),
            (COMPOSITION_FILE, COMPOSITION),
        ]);
        let problems: Vec<&str> = findings
            .violations
            .iter()
            .map(|v| v.problem.as_str())
            .collect();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("outside the composition file"))
        );
        assert!(problems.iter().any(|p| p.contains("closure")));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("not come from the handlers"))
        );
    }

    #[test]
    fn the_crate_for_nextcloud_clients_follows_the_same_rules() {
        let routes = "use axum::routing::get;\npub fn routes(route: &mut Router) {\n    route.get(\"/status.php\", async || 1);\n}\n";
        let findings = run_with(&[
            ("server/src/routes/web.rs", ROUTES),
            ("crates/nextcloud/src/routes/mod.rs", routes),
            (COMPOSITION_FILE, COMPOSITION),
        ]);
        let problems: Vec<&str> = findings
            .violations
            .iter()
            .filter(|v| v.file == "crates/nextcloud/src/routes/mod.rs")
            .map(|v| v.problem.as_str())
            .collect();
        assert!(problems.iter().any(|p| p.contains("closure")));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("outside the composition file"))
        );
    }

    #[test]
    fn axum_route_outside_remote_php_fails() {
        let composition = "fn mount() { Router::new().route(\"/files/folders\", post(x)); }\n";
        let findings = run_with(&[
            ("server/src/routes/web.rs", ROUTES),
            (COMPOSITION_FILE, composition),
        ]);
        assert!(
            findings
                .violations
                .iter()
                .any(|v| v.problem.contains("allowlist"))
        );
    }

    #[test]
    fn missing_server_is_skipped() {
        let findings = run_with(&[]);
        assert!(!findings.skipped.is_empty());
        assert!(!findings.failed());
    }
}
