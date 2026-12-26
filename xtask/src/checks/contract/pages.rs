use crate::error::Result;
use crate::lex;
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::paths::{DOCS, HANDLERS_DIR, PAGES_DIR, ROUTES_DIR, is_test_file};
use crate::sources::routes_toml::{self, Contract};
use std::collections::BTreeSet;

const FRAMEWORK_PAGES: &[&str] = &["Error"];

fn rendered_pages(repo: &Repo) -> Result<BTreeSet<String>> {
    let mut pages = BTreeSet::new();
    for dir in [HANDLERS_DIR, ROUTES_DIR] {
        for file in repo.files(dir, &["rs"])? {
            if let Ok(tokens) = lex::tokens(&file.text) {
                pages.extend(tokens.iter().filter_map(lex::Token::string_value));
            }
        }
    }
    Ok(pages)
}

pub fn check(repo: &Repo, contract: &Contract, findings: &mut Findings) -> Result<()> {
    if !repo.dir_exists(PAGES_DIR) {
        findings.skip(format!(
            "{PAGES_DIR} does not exist yet, so pages are unchecked"
        ));
        return Ok(());
    }
    let rendered = if repo.dir_exists(HANDLERS_DIR) {
        Some(rendered_pages(repo)?)
    } else {
        findings.skip(format!(
            "{HANDLERS_DIR} does not exist yet, so page rendering is unchecked"
        ));
        None
    };
    let mut declared = BTreeSet::new();
    for route in &contract.routes {
        let Some(page) = &route.page else { continue };
        declared.insert(page.clone());
        if !repo.file_exists(&format!("{PAGES_DIR}/{page}.tsx")) {
            findings.add(
                routes_toml::PATH,
                route.line,
                format!("page `{page}` of {} has no file {PAGES_DIR}/{page}.tsx", route.key()),
                format!("create the React page component at {PAGES_DIR}/{page}.tsx taking the props listed in routes.toml."),
            );
        }
        if rendered.as_ref().is_some_and(|r| !r.contains(page)) {
            findings.add(
                routes_toml::PATH,
                route.line,
                format!("no handler renders page `{page}` of {}", route.key()),
                format!("render it from a handler in {HANDLERS_DIR} with `inertia::render(\"{page}\", props! {{ ... }})`, or with `route.inertia(...)` for a page without props. Framework docs: {DOCS}"),
            );
        }
    }
    for rel in repo.list(PAGES_DIR, &["tsx"])? {
        let name = rel
            .trim_start_matches(&format!("{PAGES_DIR}/"))
            .trim_end_matches(".tsx")
            .to_owned();
        let framework = FRAMEWORK_PAGES.contains(&name.as_str());
        if !is_test_file(&rel) && !framework && !declared.contains(&name) {
            findings.add(
                &rel,
                1,
                format!("page file `{name}` has no entry in the [pages] table of routes.toml"),
                "add the route and its props to [pages] in crates/api/routes.toml, or delete the file.",
            );
        }
    }
    Ok(())
}
