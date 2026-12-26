use crate::error::Result;
use crate::lex::{self, Token, after_colons, matching_close};
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::paths::{DOCS, HANDLER_DIRS};

const BYPASS_EXTRACTORS: &[&str] = &["Bytes", "Json", "Form", "Query"];

const EXTRACTOR_ALLOWLIST: &[(&str, &str, &str)] = &[
    (
        "server/src/http/handlers/plugin_pages.rs",
        "Bytes",
        "The body is the input of the plugin's own form and reaches its handler as the text that was sent; the server does not know its fields, and Valid<T> and Request::json would trim its strings and turn empty ones into null (laravel-rust-http-0.3.0/src/http/middleware/input.rs:82-100 and 147-156). Session, CSRF, the rate limit, the body limit, the JSON content type, plugin access and network zone checks still run, and server/tests/component_http/pages.rs asserts them.",
    ),
    (
        "server/src/http/handlers/plugin_api.rs",
        "Bytes",
        "The body belongs to the plugin behind the generic HTTP ingress and is forwarded byte for byte in any media type; the server must not parse, trim or convert it (laravel-rust-http-0.3.0 docs/requests.md offers only fields and JSON). Session, CSRF, the rate limit, the 256 KiB LimitBody cap, plugin access and network zone checks still run, and server/tests/component_http asserts them.",
    ),
];

fn is_allowed(file: &str, extractor: &str) -> bool {
    EXTRACTOR_ALLOWLIST
        .iter()
        .any(|(path, name, _)| *path == file && *name == extractor)
}

fn hits(tokens: &[Token]) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let Some(next) = after_colons(tokens, index).filter(|_| token.is_ident("axum")) else {
            continue;
        };
        let end = if tokens[next].is_open('{') {
            matching_close(tokens, next).unwrap_or(next + 1)
        } else {
            tokens[next..]
                .iter()
                .position(|t| t.is_punct(';') || t.is_open('('))
                .map_or(tokens.len(), |p| next + p)
        };
        for name in BYPASS_EXTRACTORS {
            if tokens[next..end].iter().any(|t| t.is_ident(name)) {
                found.push((index, *name));
            }
        }
    }
    found
}

pub fn check(repo: &Repo, findings: &mut Findings) -> Result<()> {
    for dir in HANDLER_DIRS {
        check_dir(repo, dir, findings)?;
    }
    Ok(())
}

fn check_dir(repo: &Repo, dir: &str, findings: &mut Findings) -> Result<()> {
    for file in repo.files(dir, &["rs"])? {
        let Ok(tokens) = lex::tokens(&file.text) else {
            continue;
        };
        for (index, extractor) in hits(&tokens) {
            if is_allowed(&file.rel, extractor) {
                continue;
            }
            findings.at(&file, tokens[index].start,
                format!("the axum extractor {extractor} reads input around the framework's validation"),
                format!("use Valid<T>, Query<T> or Request::parse. A bypass needs evidence from the framework docs or source that it cannot do it, plus an entry with the reason in EXTRACTOR_ALLOWLIST in xtask/src/checks/laravel/extractors.rs. Framework docs: {DOCS}"),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn run_with(rel: &str, text: &str) -> Findings {
        let dir = fixture(&[(rel, text)]);
        let mut findings = Findings::default();
        check(&Repo::new(dir.path()), &mut findings).unwrap();
        findings
    }

    #[test]
    fn a_bypassing_extractor_without_an_entry_fails() {
        let findings = run_with(
            "server/src/http/handlers/notes.rs",
            "use axum::body::Bytes;\npub async fn store(body: Bytes) {}\n",
        );
        assert_eq!(findings.violations.len(), 1);
        assert!(findings.violations[0].problem.contains("Bytes"));
        assert!(findings.violations[0].fix.contains("EXTRACTOR_ALLOWLIST"));
    }

    #[test]
    fn grouped_imports_and_other_extractors_are_found() {
        let findings = run_with(
            "server/src/http/handlers/notes.rs",
            "use axum::{Json, body::Body};\npub async fn store() {}\n",
        );
        assert_eq!(findings.violations.len(), 1);
    }

    #[test]
    fn streaming_bodies_and_the_allowlisted_files_pass() {
        let streams = run_with(
            "server/src/http/handlers/files.rs",
            "use axum::body::Body;\nuse axum::Extension;\n",
        );
        assert!(!streams.failed());
        let allowed = run_with(
            "server/src/http/handlers/plugin_api.rs",
            "use axum::body::Bytes;\n",
        );
        assert!(!allowed.failed());
    }

    #[test]
    fn every_entry_gives_a_reason() {
        assert!(
            EXTRACTOR_ALLOWLIST
                .iter()
                .all(|(_, _, reason)| reason.len() > 60)
        );
    }
}
