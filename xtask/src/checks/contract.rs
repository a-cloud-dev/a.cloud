mod pages;
mod types;
mod usage;

use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::paths::{DOCS, ROUTES_DIR};
use crate::sources::routes_toml::{self, Contract};
use crate::sources::server_routes::{self, Registered};

const OPEN_TO_APPS: [&str; 8] = [
    "{*path}", "bundle", "drive", "files", "live", "logo", "uploads", "watch",
];

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let Some(contract) = routes_toml::load(repo)? else {
        findings.skip(format!("{} does not exist", routes_toml::PATH));
        return Ok(findings);
    };
    findings.scanned += 1;
    check_registration(repo, &contract, &mut findings)?;
    check_consent(&contract, &mut findings);
    pages::check(repo, &contract, &mut findings)?;
    usage::check(repo, &contract, &mut findings)?;
    types::check(repo, &contract, &mut findings)?;
    Ok(findings)
}

fn check_registration(repo: &Repo, contract: &Contract, findings: &mut Findings) -> Result<()> {
    if !repo.dir_exists(ROUTES_DIR) {
        findings.skip(format!(
            "{ROUTES_DIR} does not exist yet, so route registration is unchecked"
        ));
        return Ok(());
    }
    let registered = server_routes::registered(repo, findings)?;
    let composition = server_routes::composed(repo, findings)?;
    for route in &contract.routes {
        let seen = registered
            .iter()
            .chain(&composition)
            .any(|r| server_routes::matches(r, &route.method, &route.path));
        if !seen {
            findings.add(
                routes_toml::PATH,
                route.line,
                format!("{} is in routes.toml but registered nowhere in server", route.key()),
                format!("register it in {ROUTES_DIR} with `route.{}(\"{}\", handlers::<module>::<function>)`. Framework docs: {DOCS}", route.method.to_lowercase(), route.path),
            );
        }
    }
    check_unlisted(contract, &registered, findings);

    Ok(())
}

fn check_unlisted(contract: &Contract, registered: &[Registered], findings: &mut Findings) {
    let mut unresolved = 0usize;
    for reg in registered {
        let known = contract
            .routes
            .iter()
            .any(|r| server_routes::matches(reg, &r.method, &r.path));
        if !known && reg.dynamic {
            unresolved += 1;
        }
        if !known && !reg.dynamic {
            findings.add(
                &reg.file,
                reg.line,
                format!("{} {} is registered but missing from {}", reg.method, reg.path, routes_toml::PATH),
                "add it to the right table of crates/api/routes.toml first (pages, visits, http, streams, or nextcloud for the Nextcloud protocol), because the contract changes before the code; or remove the route.",
            );
        }
    }
    if unresolved > 0 {
        findings.warn(format!("{unresolved} route(s) skipped: their prefix could not be resolved (use a literal, or loop over a literal array or a const array)"));
    }
}

fn check_consent(contract: &Contract, findings: &mut Findings) {
    for route in &contract.routes {
        let inside = route.path.strip_prefix("/apps/{plugin}/");
        let first = inside.and_then(|rest| rest.split('/').next());
        if first.is_none_or(|first| OPEN_TO_APPS.contains(&first)) {
            continue;
        }
        findings.add(
            routes_toml::PATH,
            route.line,
            format!("{} lies where the page of an app can send requests by itself", route.key()),
            "an app reaches every address below /apps/{plugin}/ with the session of the person: put what a person decides somewhere else, such as /account/app-files",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::paths::GENERATED_TYPES;
    use crate::testkit::fixture;

    const TOML: &str = "[pages]\n\"GET /files\" = { page = \"files/Folder\", props = \"view: FolderView\", access = \"session\" }\n[visits]\n\"POST /files/{id}/trash\" = { access = \"session\" }\n";
    const API: &str = "#[derive(TS)]\n#[serde(rename_all = \"camelCase\")]\npub struct FolderView { pub folder_id: i64 }\n";
    const TYPES: &str = "export type FolderView = { folderId: number, };\n";
    const ROUTES: &str = "use crate::http::handlers::files;\nfn routes(route: &mut Router) {\n    route.get(\"/files\", files::index);\n    route.post(\"/files/{id}/trash\", files::trash);\n}\n";
    const HANDLER: &str = "fn index() { inertia::render(\"files/Folder\", ()); }\n";
    const PAGE: &str = "export default function Folder() { return null; }\n";
    const CLIENT: &str =
        "export const trash = (id: number) => router.post(`/files/${id}/trash`);\n";

    fn complete() -> Vec<(&'static str, &'static str)> {
        vec![
            (routes_toml::PATH, TOML),
            ("crates/api/src/lib.rs", API),
            (GENERATED_TYPES, TYPES),
            ("server/src/routes/web.rs", ROUTES),
            ("server/src/http/handlers/files.rs", HANDLER),
            ("server/resources/js/pages/files/Folder.tsx", PAGE),
            ("server/resources/js/components/Row.tsx", CLIENT),
        ]
    }

    fn run_with(replace: &[(&'static str, &'static str)]) -> Findings {
        let mut files = complete();
        files.retain(|(p, _)| !replace.iter().any(|(r, _)| r == p));
        files.extend_from_slice(replace);
        let dir = fixture(&files);
        run(&Repo::new(dir.path())).unwrap()
    }

    #[test]
    fn consistent_project_passes() {
        let findings = run_with(&[]);
        assert!(!findings.failed(), "{:?}", findings.violations);
        assert!(findings.skipped.is_empty(), "{:?}", findings.skipped);
    }

    #[test]
    fn unregistered_and_unlisted_routes_fail() {
        let routes = "fn routes(route: &mut Router) {\n    route.get(\"/files\", f::a);\n    route.get(\"/extra\", f::b);\n}\n";
        let findings = run_with(&[("server/src/routes/web.rs", routes)]);
        let problems: Vec<&str> = findings
            .violations
            .iter()
            .map(|v| v.problem.as_str())
            .collect();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("POST /files/{id}/trash") && p.contains("nowhere"))
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("GET /extra") && p.contains("missing from"))
        );
    }

    #[test]
    fn page_without_file_handler_or_entry_fails() {
        let findings = run_with(&[
            ("server/src/http/handlers/files.rs", "fn index() {}\n"),
            ("server/resources/js/pages/Orphan.tsx", PAGE),
        ]);
        let problems: Vec<&str> = findings
            .violations
            .iter()
            .map(|v| v.problem.as_str())
            .collect();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("no handler renders page"))
        );
        assert!(problems.iter().any(|p| p.contains("`Orphan` has no entry")));
    }

    #[test]
    fn missing_page_file_fails() {
        let dir = fixture(&[
            (routes_toml::PATH, TOML),
            ("server/resources/js/pages/Other.tsx", PAGE),
        ]);
        let missing = run(&Repo::new(dir.path())).unwrap();
        assert!(
            missing
                .violations
                .iter()
                .any(|v| v.problem.contains("has no file"))
        );
    }

    #[test]
    fn unused_route_and_stale_generated_types_fail() {
        let findings = run_with(&[
            (
                "server/resources/js/components/Row.tsx",
                "export const x = '/other';\n",
            ),
            (
                GENERATED_TYPES,
                "export type FolderView = { folderId: number, extra: number, };\nexport type Gone = { a: 1, };\n",
            ),
        ]);
        let problems: Vec<&str> = findings
            .violations
            .iter()
            .map(|v| v.problem.as_str())
            .collect();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("no frontend code uses it"))
        );
        assert!(problems.iter().any(|p| p.contains("has fields")));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("`Gone` no longer exists"))
        );
    }

    #[test]
    fn route_naming_an_unknown_type_fails() {
        let toml = "[pages]\n\"GET /files\" = { page = \"files/Folder\", props = \"view: Nope\", access = \"session\" }\n";
        let findings = run_with(&[(routes_toml::PATH, toml)]);
        assert!(
            findings
                .violations
                .iter()
                .any(|v| v.problem.contains("`Nope`"))
        );
    }

    #[test]
    fn missing_folders_are_skipped_loudly() {
        let dir = fixture(&[(routes_toml::PATH, TOML)]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert!(findings.skipped.len() >= 3);
    }

    #[test]
    fn what_a_person_decides_does_not_lie_among_the_addresses_of_an_app() {
        let toml = "[visits]\n\"POST /apps/{plugin}/uploads\" = { access = \"session\" }\n\"POST /apps/{plugin}/choices\" = { access = \"session\" }\n";

        let findings = run_with(&[(routes_toml::PATH, toml)]);

        let told = |word: &str| {
            let mut all = findings.violations.iter();
            all.any(|v| v.problem.contains("by itself") && v.problem.contains(word))
        };
        assert!(told("choices"));
        assert!(!told("uploads"));
    }
}
