use crate::error::Result;
use crate::repo::Repo;
use crate::report::{Findings, Violation};
use crate::sources::paths::{JS_DIR, TS_EXTENSIONS, is_test_file};
use crate::sources::routes_toml::{self, Contract, Route, normalize};
use std::collections::BTreeSet;

fn string_literals(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines() {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if matches!(chars[i], '\'' | '"' | '`') {
                let quote = chars[i];
                if let Some(len) = chars[i + 1..].iter().position(|c| *c == quote) {
                    found.push(chars[i + 1..i + 1 + len].iter().collect());
                    i += len + 2;
                    continue;
                }
            }
            i += 1;
        }
    }
    found
}

fn normalized_literal(literal: &str) -> String {
    let mut out = String::new();
    let mut rest = literal;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        out.push_str("{}");
        rest = rest[start..]
            .find('}')
            .map_or("", |end| &rest[start + end + 1..]);
    }
    out.push_str(rest);
    normalize(out.split('?').next().unwrap_or(""))
}

pub fn check(repo: &Repo, contract: &Contract, findings: &mut Findings) -> Result<()> {
    let mut used = BTreeSet::new();
    for file in repo.written_files(JS_DIR, TS_EXTENSIONS)? {
        if is_test_file(&file.rel) {
            continue;
        }
        used.extend(
            string_literals(&file.text)
                .iter()
                .map(|l| normalized_literal(l)),
        );
    }
    if used.is_empty() {
        findings.skip(format!(
            "{JS_DIR} has no source files yet, so frontend use of routes is unchecked"
        ));
        return Ok(());
    }
    for route in contract.routes.iter().filter(|r| r.used_by_frontend_code()) {
        if !used.contains(&normalize(&route.path)) {
            findings.push(unused_route(route));
        }
    }
    Ok(())
}

fn unused_route(route: &Route) -> Violation {
    Violation::new(
        routes_toml::PATH,
        route.line,
        format!(
            "{} is in routes.toml but no frontend code uses it",
            route.key()
        ),
        "call it from a page or component with the full path as one literal or template literal (for example `/files/${id}/trash`) through the Inertia router or the HTTP module; or remove the route from routes.toml.",
    )
}
