use crate::error::Result;
use crate::lex::{self, Token, matching_close};
use crate::repo::Repo;
use crate::report::Findings;
use crate::text;

struct Allowed {
    krate: &'static str,
    file: &'static str,
    call: &'static str,
    reason: &'static str,
}

const ALLOWLIST: &[Allowed] = &[Allowed {
    krate: "crates/runtime",
    file: "crates/runtime/src/ready/map.rs",
    call: "unsafe{Component::deserialize_file(engine,path)}",
    reason: "Approved by the owner on 2026-12-25. wasmtime 48 offers no safe way to load compiled code: Component::deserialize_file trusts the file (wasmtime-48.0.12/src/runtime/component/component.rs). The file is a nameless copy whose MAC the server checked while copying, see docs/platform-2/ready-apps.md.",
}];
const TEST_GUESTS: &str = "/tests/";
const LINT: &str = "unsafe_code";
const FIX: &str = "write it without `unsafe`. A new place needs the owner's yes and an entry with the reason in ALLOWLIST of xtask/src/checks/unsafe_code.rs.";
const ELSEWHERE: &str = "a crate that may hold `unsafe` takes in code by `include!` or `#[path]`, which this check cannot follow";
const LINTS_FIX: &str = "keep `unsafe_code = \"forbid\"` in the workspace and `[lints] workspace = true` in the crate; only the crate of an allowlist entry repeats the lints of the workspace, with `unsafe_code = \"deny\"`.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for file in repo.own_files("", &["rs"])? {
        findings.scanned += 1;
        for offset in code_from_elsewhere(&file.rel, &file.text) {
            findings.at(&file, offset, ELSEWHERE, FIX);
        }
        for (offset, problem) in unsafe_places(&file.rel, &file.text) {
            findings.at(&file, offset, problem, FIX);
        }
    }
    check_lints(repo, &mut findings)?;
    Ok(findings)
}

pub(super) fn is_the_allowed_attribute(rel: &str, tokens: &[Token], index: usize) -> bool {
    if !ALLOWLIST.iter().any(|allowed| allowed.file == rel) {
        return false;
    }
    let Some(close) = matching_close(tokens, index + 1) else {
        return false;
    };
    let names: Vec<&str> = tokens[index..close]
        .iter()
        .filter_map(Token::ident)
        .collect();
    names == ["expect", LINT, "reason"]
}

fn unsafe_places(rel: &str, text: &str) -> Vec<(usize, String)> {
    let tokens = match lex::tokens(text) {
        Ok(tokens) => tokens,
        Err(message) => return vec![(0, format!("cannot be read for `unsafe`: {message}"))],
    };
    let allowed = ALLOWLIST.iter().find(|allowed| allowed.file == rel);
    let mut call = allowed.map(|allowed| allowed.call);
    let mut found = Vec::new();
    for token in tokens.iter().filter(|token| token.is_ident("unsafe")) {
        let code = text[token.start..].split_whitespace().collect::<String>();
        if call.take_if(|call| code.starts_with(*call)).is_none() {
            let problem = allowed.map_or_else(
                || "`unsafe` outside the allowlist".to_owned(),
                |allowed| format!("another `unsafe` than the allowed one: {}", allowed.reason),
            );
            found.push((token.start, problem));
        }
    }
    found
}

fn code_from_elsewhere(rel: &str, text: &str) -> Vec<usize> {
    let is_watched = ALLOWLIST
        .iter()
        .filter_map(|allowed| rel.strip_prefix(allowed.krate))
        .any(|rest| rest.starts_with('/'));
    if !is_watched {
        return Vec::new();
    }
    let tokens = lex::tokens(text).unwrap_or_default();
    let is_path = |index: usize| {
        tokens[index].is_ident("path")
            && tokens.get(index + 1).is_some_and(|next| next.is_punct('='))
            && is_in_attribute(&tokens, index)
    };
    (0..tokens.len())
        .filter(|&index| tokens[index].is_ident("include") || is_path(index))
        .map(|index| tokens[index].start)
        .collect()
}

fn is_in_attribute(tokens: &[Token], index: usize) -> bool {
    (1..index).any(|open| {
        tokens[open].is_open('[')
            && (tokens[open - 1].is_punct('#') || tokens[open - 1].is_punct('!'))
            && matching_close(tokens, open).is_some_and(|close| index < close)
    })
}

fn check_lints(repo: &Repo, findings: &mut Findings) -> Result<()> {
    let Some((_, root)) = repo.toml::<toml::Table>("Cargo.toml")? else {
        return Ok(());
    };
    let shared = root.get("workspace").and_then(lints_of);
    let workspace = shared.unwrap_or_default();
    if level(&workspace) != Some("forbid") {
        let problem = "the workspace does not forbid `unsafe`";
        findings.add("Cargo.toml", 1, problem, LINTS_FIX);
    }
    for manifest in repo.own_files("", &["toml"])? {
        let Some(dir) = manifest.rel.strip_suffix("/Cargo.toml") else {
            continue;
        };
        if dir.contains(TEST_GUESTS) {
            continue;
        }
        let parsed: toml::Value = text::toml(&manifest.rel, &manifest.text)?;
        let expected = match ALLOWLIST.iter().find(|allowed| allowed.krate == dir) {
            Some(_) => with_deny(&workspace),
            None => toml::toml! { workspace = true },
        };
        if lints_of(&parsed) != Some(expected) {
            let problem = "the lints of the crate differ from those of the workspace";
            findings.add(&manifest.rel, 1, problem, LINTS_FIX);
        }
    }
    Ok(())
}

fn lints_of(holder: &toml::Value) -> Option<toml::Table> {
    holder.get("lints")?.as_table().cloned()
}

fn level(lints: &toml::Table) -> Option<&str> {
    lints.get("rust")?.get(LINT)?.as_str()
}

fn with_deny(lints: &toml::Table) -> toml::Table {
    let mut changed = lints.clone();
    if let Some(rust) = changed.get_mut("rust").and_then(toml::Value::as_table_mut) {
        rust.insert(LINT.to_owned(), "deny".into());
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const MAP: &str = "crates/runtime/src/ready/map.rs";
    const CALL: &str = "fn a() { unsafe { Component::deserialize_file(engine, path) } }\n";

    #[test]
    fn only_the_one_allowed_call_passes() {
        assert!(unsafe_places(MAP, CALL).is_empty());
        assert_eq!(unsafe_places(MAP, &CALL.repeat(2)).len(), 1);
        assert_eq!(unsafe_places("crates/runtime/src/load.rs", CALL).len(), 1);
        assert_eq!(unsafe_places("crates/core/tests/a.rs", CALL).len(), 1);
        assert_eq!(unsafe_places(MAP, "fn a() { unsafe { other() } }").len(), 1);
        assert_eq!(unsafe_places(MAP, "unsafe fn a() {}").len(), 1);
        let longer = CALL.replace("path) }", "path); other() }");
        assert_eq!(unsafe_places(MAP, &longer).len(), 1);
        assert!(unsafe_places("a.rs", "const A: &str = \"unsafe\";").is_empty());
    }

    #[test]
    fn the_crate_with_the_call_takes_in_no_code_the_check_cannot_follow() {
        let count = |rel: &str, text: &str| code_from_elsewhere(rel, text).len();
        let load = "crates/runtime/src/load.rs";

        assert_eq!(count(load, "include!(\"a.txt\");"), 1);
        assert_eq!(count(load, "use std::include as other;"), 1);
        assert_eq!(count(load, "#[path = \"a.txt\"] mod a;"), 1);
        assert_eq!(count(load, "#[cfg_attr(unix, path = \"a.txt\")] mod a;"), 1);
        assert_eq!(count(load, "let path = include_str!(\"a.txt\");"), 0);
        assert_eq!(count("crates/core/src/lib.rs", "include!(\"a.txt\");"), 0);
    }

    #[test]
    fn only_the_attribute_for_unsafe_in_that_file_is_allowed() {
        let is_allowed =
            |rel: &str, text: &str| is_the_allowed_attribute(rel, &lex::tokens(text).unwrap(), 0);
        let good = "#[expect(unsafe_code, reason = \"why\")] fn a() {}";

        assert!(is_allowed(MAP, good));
        assert!(!is_allowed("crates/runtime/src/load.rs", good));
        assert!(!is_allowed(
            MAP,
            "#[expect(unsafe_code, unused, reason = \"why\")] fn a() {}"
        ));
        assert!(!is_allowed(
            MAP,
            "#[allow(unsafe_code, reason = \"why\")] fn a() {}"
        ));
        assert!(!is_allowed(MAP, "#[expect(unsafe_code)] fn a() {}"));
    }

    #[test]
    fn lints_may_differ_in_the_allowed_crate_and_only_for_unsafe() {
        let workspace = "[workspace]\nmembers = [\"crates/*\"]\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\nunused_must_use = \"deny\"\n";
        let deny = "[package]\nname = \"acloud-runtime\"\n[lints.rust]\nunsafe_code = \"deny\"\nunused_must_use = \"deny\"\n";
        let shared = "[package]\nname = \"acloud-core\"\n[lints]\nworkspace = true\n";
        let failures = |root: &str, runtime: &str, core: &str| {
            let dir = fixture(&[
                ("Cargo.toml", root),
                ("crates/runtime/Cargo.toml", runtime),
                ("crates/core/Cargo.toml", core),
            ]);
            run(&Repo::new(dir.path())).unwrap().violations.len()
        };

        assert_eq!(failures(workspace, deny, shared), 0);
        assert_eq!(failures(workspace, deny, deny), 1);
        assert_eq!(
            failures(
                workspace,
                &deny.replace("unused_must_use = \"deny\"\n", ""),
                shared
            ),
            1
        );
        assert_eq!(
            failures(&workspace.replace("forbid", "deny"), deny, shared),
            1
        );
    }

    #[test]
    fn a_workspace_without_lints_does_not_pass_in_silence() {
        let shared = "[package]\nname = \"acloud-core\"\n[lints]\nworkspace = true\n";
        let dir = fixture(&[
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
            ("crates/core/Cargo.toml", shared),
        ]);
        let found = run(&Repo::new(dir.path())).unwrap().violations;
        assert_eq!(found.len(), 1);
        assert!(found[0].problem.contains("does not forbid"));
    }

    #[test]
    fn every_entry_has_a_reason() {
        assert!(ALLOWLIST.iter().all(|allowed| allowed.reason.len() > 40));
    }
}
