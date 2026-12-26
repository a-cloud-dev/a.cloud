mod protocol;

use self::protocol::Protocol;
use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::paths::PROTOCOL_PREFIXES;
use crate::sources::routes_toml::{self, Contract, Table, normalize};
use crate::sources::tests_ref;
use crate::text::line_with;
use serde::Deserialize;
use std::collections::BTreeSet;

pub const PATH: &str = "docs/feature-map.toml";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Map {
    #[serde(default)]
    feature: Vec<Feature>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Feature {
    id: String,
    area: String,
    title: String,
    status: Status,
    ui: Ui,
    endpoints: Vec<String>,
    #[serde(default)]
    tests: Vec<String>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Status {
    Planned,
    Done,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ui {
    route: String,
    control: String,
}

struct Context<'a> {
    repo: &'a Repo,
    text: &'a str,
    contract: Option<&'a Contract>,
    protocol: &'a Protocol,
}

impl Context<'_> {
    fn fail(&self, findings: &mut Findings, needle: &str, problem: String, fix: &str) {
        findings.add(PATH, line_with(self.text, needle), problem, fix);
    }
}

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let Some((text, map)) = repo.toml::<Map>(PATH)? else {
        findings.skip(format!("{PATH} does not exist"));
        return Ok(findings);
    };
    findings.scanned = 1;
    let contract = routes_toml::load(repo)?;
    if contract.is_none() {
        findings.skip(format!(
            "{} does not exist, so endpoints and routes are unchecked",
            routes_toml::PATH
        ));
    }
    let protocol = Protocol::load(repo, &mut findings)?;
    let context = Context {
        repo,
        text: &text,
        contract: contract.as_ref(),
        protocol: &protocol,
    };
    let mut ids = BTreeSet::new();
    let mut covered = BTreeSet::new();
    for feature in &map.feature {
        if !ids.insert(feature.id.clone()) {
            context.fail(
                &mut findings,
                &feature.id,
                format!("feature id `{}` is used twice", feature.id),
                "give every feature a unique id.",
            );
        }
        check_feature(&context, feature, &mut covered, &mut findings)?;
    }
    report_uncovered(contract.as_ref(), &covered, &mut findings);
    let planned = map
        .feature
        .iter()
        .filter(|f| f.status == Status::Planned)
        .count();
    if planned > 0 {
        findings.warn(format!(
            "{planned} of {} features are still planned, without a proving test",
            map.feature.len()
        ));
    }
    Ok(findings)
}

fn check_feature(
    context: &Context,
    feature: &Feature,
    covered: &mut BTreeSet<String>,
    findings: &mut Findings,
) -> Result<()> {
    if feature.area.trim().is_empty()
        || feature.title.trim().is_empty()
        || feature.ui.control.trim().is_empty()
    {
        context.fail(
            findings,
            &feature.id,
            format!("feature `{}` needs area, title and ui.control", feature.id),
            "fill in what the user sees and where: ui.route and ui.control.",
        );
    }
    check_ui(feature, context, findings);
    for endpoint in &feature.endpoints {
        covered.insert(normalize_endpoint(endpoint));
        if let Some(problem) = endpoint_problem(endpoint, context.contract, context.protocol) {
            context.fail(findings, endpoint, format!("feature `{}`: {problem}", feature.id), "list only endpoints that exist: a key of crates/api/routes.toml, or a Nextcloud protocol route implemented in server, crates/dav or crates/nextcloud.");
        }
    }
    for reference in &feature.tests {
        if let Some(problem) = tests_ref::problem(context.repo, reference)? {
            context.fail(
                findings,
                reference,
                format!("feature `{}`: {problem}", feature.id),
                "name a test that exists as `path/to/file.rs::test_name`, or write the test first.",
            );
        }
    }
    if feature.status == Status::Done && feature.tests.is_empty() {
        context.fail(
            findings,
            &feature.id,
            format!("feature `{}` is done but has no proving test", feature.id),
            "add the test that proves it to `tests`, or set status = \"planned\".",
        );
    }
    Ok(())
}

fn normalize_endpoint(endpoint: &str) -> String {
    endpoint.split_once(' ').map_or_else(
        || endpoint.to_owned(),
        |(m, p)| format!("{m} {}", normalize(p)),
    )
}

fn check_ui(feature: &Feature, context: &Context, findings: &mut Findings) {
    let Some(contract) = context.contract else {
        return;
    };
    let route = normalize(&feature.ui.route);
    let is_page = contract
        .routes
        .iter()
        .any(|r| r.table == Table::Pages && normalize(&r.path) == route);
    if !is_page {
        context.fail(
            findings,
            &feature.id,
            format!(
                "feature `{}`: ui.route `{}` is not a page in the [pages] table of routes.toml",
                feature.id, feature.ui.route
            ),
            "name the page route where the user finds the feature.",
        );
    }
}

fn report_uncovered(
    contract: Option<&Contract>,
    covered: &BTreeSet<String>,
    findings: &mut Findings,
) {
    for route in contract.iter().flat_map(|c| &c.routes) {
        if !covered.contains(&normalize_endpoint(&route.key())) {
            findings.add(
                routes_toml::PATH,
                route.line,
                format!("{} belongs to no feature in {PATH}", route.key()),
                "add the endpoint to the feature it serves, or add a feature with its ui route, control and proving test.",
            );
        }
    }
}

fn endpoint_problem(
    endpoint: &str,
    contract: Option<&Contract>,
    protocol: &Protocol,
) -> Option<String> {
    let Some((method, path)) = endpoint.split_once(' ') else {
        return Some(format!("endpoint `{endpoint}` must look like `GET /path`"));
    };
    if PROTOCOL_PREFIXES.iter().any(|p| path.starts_with(p)) {
        return protocol.problem(method, path);
    }
    let contract = contract?;
    let known = contract
        .routes
        .iter()
        .any(|r| r.method == method && normalize(&r.path) == normalize(path));
    (!known).then(|| format!("endpoint `{endpoint}` is not in routes.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const ROUTES: &str = "[pages]\n\"GET /files\" = { page = \"files/Folder\", props = \"\", access = \"session\" }\n[visits]\n\"POST /files/{id}/trash\" = { access = \"session\" }\n";
    const TEST: &str = "#[test]\nfn trashing_hides_the_file() {}\n";

    fn map(status: &str, endpoints: &str, tests: &str, route: &str) -> String {
        format!(
            "[[feature]]\nid = \"trash.move\"\narea = \"trash\"\ntitle = \"Move to trash\"\nstatus = \"{status}\"\nendpoints = [{endpoints}]\ntests = [{tests}]\n[feature.ui]\nroute = \"{route}\"\ncontrol = \"Row menu, Delete\"\n"
        )
    }

    fn run_with(feature_map: &str) -> Findings {
        let dir = fixture(&[
            (routes_toml::PATH, ROUTES),
            (PATH, feature_map),
            ("crates/core/tests/trash.rs", TEST),
            (
                "crates/dav/src/lib.rs",
                "fn r() { let m = \"PROPFIND\"; let p = \"/remote.php/dav/files\"; }\n",
            ),
        ]);
        run(&Repo::new(dir.path())).unwrap()
    }

    const BOTH: &str = "\"GET /files\", \"POST /files/{id}/trash\"";

    #[test]
    fn complete_done_feature_passes() {
        let findings = run_with(&map(
            "done",
            BOTH,
            "\"crates/core/tests/trash.rs::trashing_hides_the_file\"",
            "/files",
        ));
        assert!(!findings.failed(), "{:?}", findings.violations);
    }

    #[test]
    fn missing_test_endpoint_page_and_done_without_test_fail() {
        let findings = run_with(&map(
            "done",
            "\"POST /files/{id}/nope\", \"GET /files\"",
            "\"crates/core/tests/trash.rs::gone\"",
            "/nowhere",
        ));
        let problems: Vec<&str> = findings
            .violations
            .iter()
            .map(|v| v.problem.as_str())
            .collect();
        assert!(problems.iter().any(|p| p.contains("not in routes.toml")));
        assert!(problems.iter().any(|p| p.contains("no function `gone`")));
        assert!(problems.iter().any(|p| p.contains("not a page")));
        assert!(problems.iter().any(|p| p.contains("belongs to no feature")));
        let none = run_with(&map("done", BOTH, "", "/files"));
        assert!(
            none.violations
                .iter()
                .any(|v| v.problem.contains("no proving test"))
        );
    }

    #[test]
    fn planned_features_warn_and_protocol_endpoints_are_checked() {
        let ok = run_with(&map(
            "planned",
            &format!("{BOTH}, \"PROPFIND /remote.php/dav/files/{{user}}\""),
            "",
            "/files",
        ));
        assert!(!ok.failed(), "{:?}", ok.violations);
        assert_eq!(ok.warnings.len(), 1);
        let bad = run_with(&map(
            "planned",
            &format!("{BOTH}, \"MKCOL /remote.php/dav/uploads/{{user}}\""),
            "",
            "/files",
        ));
        assert_eq!(bad.violations.len(), 1);
    }

    #[test]
    fn missing_map_is_skipped_and_unknown_keys_are_errors() {
        let dir = fixture(&[]);
        assert_eq!(run(&Repo::new(dir.path())).unwrap().skipped.len(), 1);
        let dir = fixture(&[(PATH, "[[feature]]\nbogus = 1\n")]);
        assert!(run(&Repo::new(dir.path())).is_err());
    }
}
