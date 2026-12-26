use super::routes_toml::{self, PATH, Trail};
use crate::error::Result;
use crate::repo::Repo;
use crate::report::{Findings, Violation};

const FIX: &str = "add `trail = { action = \"…\", object = \"…\" }` to its entry, `trail = { action = \"…\", by = \"core\" }` (or \"handler\") when the code behind it writes the row itself, or `trail = { none = \"why nobody needs it\" }`";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let Some(contract) = routes_toml::load(repo)? else {
        findings.skip(format!("{PATH} does not exist"));
        return Ok(findings);
    };
    findings.scanned = 1;
    for route in contract.routes {
        let problem = match route.trail {
            Trail::Missing if route.method != "GET" => "says nothing about the audit trail",
            Trail::Unreasoned => "is kept out of the audit trail without a reason",
            Trail::Missing | Trail::Said => continue,
        };
        findings.push(Violation::new(
            PATH,
            route.line,
            format!("{} {problem}", route.key()),
            FIX,
        ));
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn problems(entry: &str) -> Vec<String> {
        let dir = fixture(&[(PATH, &format!("[visits]\n{entry}\n"))]);
        run(&Repo::new(dir.path()))
            .unwrap()
            .violations
            .into_iter()
            .map(|violation| violation.problem)
            .collect()
    }

    #[test]
    fn a_route_that_changes_something_says_what_the_trail_keeps() {
        assert_eq!(
            problems("\"POST /things\" = { access = \"admin\" }"),
            ["POST /things says nothing about the audit trail"]
        );
        assert_eq!(
            problems("\"POST /things\" = { trail = { none = \" \" } }"),
            ["POST /things is kept out of the audit trail without a reason"]
        );
        for said in [
            "\"GET /things\" = { access = \"admin\" }",
            "\"POST /things\" = { trail = { action = \"thing.create\", object = \"thing\" } }",
            "\"POST /things\" = { trail = { action = \"thing.create\", by = \"core\" } }",
            "\"POST /things\" = { trail = { none = \"changes nothing\" } }",
        ] {
            assert!(problems(said).is_empty(), "{said}");
        }
    }
}
