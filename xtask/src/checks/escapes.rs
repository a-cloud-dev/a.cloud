use super::unsafe_code;
use crate::error::Result;
use crate::lex::{self, Token, matching_close};
use crate::repo::{Repo, is_generated, is_vendored, line_of};
use crate::report::{Findings, Violation};

const SILENCING_ATTRIBUTES: &[&str] = &["allow", "expect"];
const TEST_ONLY_ATTRIBUTES: &[&str] = &["expect"];
const PLACEHOLDER_MACROS: &[&str] = &["todo", "unimplemented"];
const ATTRIBUTE_FIX: &str = "remove the attribute and fix what the lint reports; if the lint is wrong for the whole workspace, change [workspace.lints] in Cargo.toml instead of silencing one spot.";
const PLACEHOLDER_FIX: &str =
    "implement it now, return a typed error, or leave the function out until it is needed.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for file in repo.files("", &["rs"])? {
        if is_generated(&file.rel, &file.text) || is_vendored(&file.rel) {
            continue;
        }
        findings.scanned += 1;
        match rust_escapes(&file.rel, &file.text) {
            Ok(found) => report(&file.rel, &file.text, found, &mut findings),
            Err(message) => unparsable(&file.rel, &message, &mut findings),
        }
    }
    Ok(findings)
}

struct Escape {
    offset: usize,
    problem: String,
    fix: &'static str,
}

fn report(rel: &str, text: &str, found: Vec<Escape>, findings: &mut Findings) {
    for escape in found {
        let line = line_of(text, escape.offset);
        findings.push(Violation::new(rel, line, escape.problem, escape.fix));
    }
}

fn unparsable(rel: &str, message: &str, findings: &mut Findings) {
    findings.push(Violation::new(
        rel,
        1,
        format!("cannot parse, so escape hatches cannot be ruled out: {message}"),
        "fix the syntax error first",
    ));
}

pub(super) fn is_test_path(rel: &str) -> bool {
    rel.split('/').any(|part| part == "tests") || rel.ends_with("/tests.rs")
}

pub(super) fn cfg_test_ranges(tokens: &[Token]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    for (index, window) in tokens.windows(7).enumerate() {
        let is_cfg_test = window[0].is_punct('#')
            && window[1].is_open('[')
            && window[2].is_ident("cfg")
            && window[3].is_open('(')
            && window[4].is_ident("test")
            && window[5].kind == lex::Kind::Close(')')
            && window[6].kind == lex::Kind::Close(']');
        let body = tokens[index + 7..].iter().position(|t| t.is_open('{'));
        if let (true, Some(offset)) = (is_cfg_test, body) {
            let open = index + 7 + offset;
            ranges.extend(matching_close(tokens, open).map(|close| (open, close)));
        }
    }
    ranges
}

fn rust_escapes(rel: &str, text: &str) -> std::result::Result<Vec<Escape>, String> {
    let tokens = lex::tokens(text)?;
    let test_ranges = cfg_test_ranges(&tokens);
    let test_file = is_test_path(rel);
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if let Some(name) = placeholder_macro(&tokens, index) {
            found.push(Escape {
                offset: token.start,
                problem: format!("`{name}!` is an unfinished placeholder"),
                fix: PLACEHOLDER_FIX,
            });
        }
        let in_tests = test_file
            || test_ranges
                .iter()
                .any(|(open, close)| *open < index && index < *close);
        let silenced = silencing_attribute(&tokens, index)
            .filter(|_| !unsafe_code::is_the_allowed_attribute(rel, &tokens, index))
            .filter(|name| !(in_tests && TEST_ONLY_ATTRIBUTES.contains(&name.as_str())));
        if let Some(name) = silenced {
            found.push(Escape {
                offset: token.start,
                problem: format!("`#[{name}(...)]` silences a lint instead of fixing its cause"),
                fix: ATTRIBUTE_FIX,
            });
        }
    }
    Ok(found)
}

fn placeholder_macro(tokens: &[Token], index: usize) -> Option<&str> {
    let name = tokens[index].ident()?;
    let is_macro_call = tokens.get(index + 1).is_some_and(|t| t.is_punct('!'));
    (is_macro_call && PLACEHOLDER_MACROS.contains(&name)).then_some(name)
}

fn silencing_attribute(tokens: &[Token], index: usize) -> Option<String> {
    if !tokens[index].is_punct('#') {
        return None;
    }
    let mut open = index + 1;
    if tokens.get(open).is_some_and(|t| t.is_punct('!')) {
        open += 1;
    }
    if !tokens.get(open)?.is_open('[') {
        return None;
    }
    let head = tokens.get(open + 1)?.ident()?;
    if SILENCING_ATTRIBUTES.contains(&head) {
        return Some(head.to_owned());
    }
    if head == "cfg_attr" {
        let close = matching_close(tokens, open)?;
        return tokens[open..close]
            .iter()
            .filter_map(Token::ident)
            .find(|name| SILENCING_ATTRIBUTES.contains(name))
            .map(str::to_owned);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn problems(text: &str) -> Vec<String> {
        rust_escapes("crates/core/src/lib.rs", text)
            .unwrap()
            .into_iter()
            .map(|e| e.problem)
            .collect()
    }

    #[test]
    fn allow_inner_and_cfg_attr_attributes_are_found() {
        let source = "#![allow(dead_code)]\n#[allow(unused)]\nfn a() {}\n#[cfg_attr(test, allow(unused))]\nfn b() {}\n";
        assert_eq!(problems(source).len(), 3);
    }

    #[test]
    fn todo_and_unimplemented_macros_are_found_but_not_strings_or_idents() {
        let source =
            "fn a() { todo!(); unimplemented!(\"x\"); let todo = 1; let s = \"todo!()\"; }\n";
        assert_eq!(problems(source).len(), 2);
    }

    #[test]
    fn expect_is_banned_outside_tests_only() {
        let lib = "#[expect(unused)]\nfn a() {}\n";
        assert_eq!(problems(lib).len(), 1);
        let in_module = "#[cfg(test)]\nmod tests {\n    #[expect(unused)]\n    fn a() {}\n}\n#[expect(unused)]\nfn b() {}\n";
        assert_eq!(problems(in_module).len(), 1);
        assert!(
            rust_escapes("crates/core/tests/it/main.rs", lib)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            rust_escapes(
                "crates/core/tests/it/main.rs",
                "#[allow(unused)]\nfn a() {}\n"
            )
            .unwrap()
            .len(),
            1
        );
    }

    #[test]
    fn other_attributes_are_fine() {
        assert!(problems("#[derive(Debug)]\n#[cfg(test)]\nfn a() {}\n").is_empty());
    }

    #[test]
    fn failing_fixture_reports_rust_with_lines() {
        let dir = fixture(&[(
            "crates/core/src/lib.rs",
            "fn a() {}\n#[allow(unused)]\nfn b() {}\n",
        )]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        let found: Vec<(&str, usize)> = findings
            .violations
            .iter()
            .map(|v| (v.file.as_str(), v.line))
            .collect();
        assert_eq!(found, [("crates/core/src/lib.rs", 2)]);
    }

    #[test]
    fn passing_fixture_is_clean() {
        let dir = fixture(&[(
            "crates/core/src/lib.rs",
            "fn a() -> Result<(), String> { Ok(()) }\n",
        )]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert!(!findings.failed());
        assert!(findings.skipped.is_empty());
    }
}
