use super::laravel::{DOCS, HANDLERS_DIR};
use crate::error::Result;
use crate::lex::{self, Token, matching_close};
use crate::repo::{Repo, line_of};
use crate::report::{Findings, Violation};

const BYPASS_EXTRACTORS: &[&str] = &["Bytes", "Json", "Form", "Query"];

pub const EXTRACTOR_ALLOWLIST: &[(&str, &str, &str)] = &[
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
    (
        "server/src/http/handlers/editing_ops.rs",
        "Bytes",
        "The params of an editing command are opaque engine JSON whose strings are the typed text itself: a space typed at the end of a run and an empty string are content. Valid<T> and Request::json run TrimStrings and ConvertEmptyStringsToNull over every string of the body (laravel-rust-http-0.3.0/src/http/middleware/input.rs:82-100 and 147-156, src/validation/request.rs:43), which would change the text that every collaborator replays, and the nested tree has no paths that except() could name. SubmitOps and PresenceUpdate live in crates/api, which must not depend on the framework, so they cannot derive FromInput. The body is read with serde from the raw bytes; CSRF, session and the 2 MiB body limit still run, and acloud-core validates sizes, depth, command names and the batch and tests assert the 422, 413 and 429 answers.",
    ),
    (
        "server/src/http/handlers/office_bytes.rs",
        "Bytes",
        "The body is the edited file itself (a DOCX, XLSX or PPTX package written by an editor engine), raw bytes with no JSON to validate, exactly like the content upload of a file. The revision and checkpoint flag are validated through Query<Stored>; CSRF, session, the body limit and the file permission check (UPDATE) still run, the revision is compared with the stored etag, and the bytes are validated by the sandboxed converter child before they become a version.",
    ),
    (
        "server/src/http/handlers/editing_checkpoints.rs",
        "Bytes",
        "The body is the produced file itself (a DOCX, XLSX or PPTX package), raw bytes with no JSON to validate, exactly like the content upload of a file. The path, epoch, upToSeq and revision are validated through Query<Position>; CSRF, session, the 96 MiB body limit and the file permission check (UPDATE) still run, and the bytes go through the ordinary file save path with its quota and lock checks.",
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
        let colons = tokens.get(index + 1).is_some_and(|t| t.is_punct(':'))
            && tokens.get(index + 2).is_some_and(|t| t.is_punct(':'));
        if !token.is_ident("axum") || !colons {
            continue;
        }
        let end = match tokens.get(index + 3) {
            Some(t) if t.is_open('{') => matching_close(tokens, index + 3).unwrap_or(index + 4),
            _ => tokens[index + 3..]
                .iter()
                .position(|t| t.is_punct(';') || t.is_open('('))
                .map_or(tokens.len(), |p| index + 3 + p),
        };
        for name in BYPASS_EXTRACTORS {
            if tokens[index + 3..end.max(index + 3)]
                .iter()
                .any(|t| t.is_ident(name))
            {
                found.push((index, *name));
            }
        }
    }
    found
}

pub fn check(repo: &Repo, findings: &mut Findings) -> Result<()> {
    for file in repo.files(HANDLERS_DIR, &["rs"])? {
        let Ok(tokens) = lex::tokens(&file.text) else {
            continue;
        };
        for (index, extractor) in hits(&tokens) {
            if is_allowed(&file.rel, extractor) {
                continue;
            }
            findings.push(Violation::new(
                &file.rel,
                line_of(&file.text, tokens[index].start),
                format!("the axum extractor {extractor} reads input around the framework's validation"),
                format!("use Valid<T>, Query<T> or Request::parse. A bypass needs evidence from the framework docs or source that it cannot do it, plus an entry with the reason in EXTRACTOR_ALLOWLIST in xtask/src/checks/laravel_extractors.rs. Framework docs: {DOCS}"),
            ));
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
