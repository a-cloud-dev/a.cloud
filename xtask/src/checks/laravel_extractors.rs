use super::laravel::{DOCS, HANDLERS_DIR};
use crate::error::Result;
use crate::lex::{self, Token, matching_close};
use crate::repo::{Repo, line_of};
use crate::report::{Findings, Violation};

const BYPASS_EXTRACTORS: &[&str] = &["Bytes", "Json", "Form", "Query"];

pub const EXTRACTOR_ALLOWLIST: &[(&str, &str, &str)] = &[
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
        "server/src/http/handlers/admin_store.rs",
        "Bytes",
        "The upload body is a signed binary .acpkg tar.zst archive whose exact bytes are hashed with SHA-256 and verified against an Ed25519 signature before extraction; Valid<T> and Request::json cannot read binary archives (laravel-rust-http-0.3.0 docs/requests.md offers only fields and JSON). CSRF, session, admin auth and the 16 MiB package cap in acloud-plugins::package::verify_and_extract enforce security, and server/tests/plugins_store.rs asserts 422 on tampered packages.",
    ),
    (
        "server/src/http/handlers/plugin_runtime.rs",
        "Bytes",
        "Plugin action payloads, inbound webhook bodies and public form submissions carry arbitrary plugin-defined JSON whose nested keys and whitespace must stay verbatim (Valid<T> runs TrimStrings and ConvertEmptyStringsToNull over every string in laravel-rust-http-0.3.0/src/http/middleware/input.rs:82-100 and 147-156, and PluginActionRequest lives in crates/api without framework derives). ZoneGuard, CapabilityGuard, rate limits, CSRF and Wasmtime fuel/memory limits still run.",
    ),
    (
        "server/src/http/handlers/plugin_editor.rs",
        "Bytes",
        "The body is the edited file content itself (Markdown, text or binary payload written by a filetype editor plugin), raw bytes with no form or JSON fields to validate (laravel-rust-http-0.3.0 docs/requests.md offers only fields and JSON). The revision query parameter is validated through Query<PluginSaveQuery>; CSRF, session, the 32 MiB LimitBody cap, IAM OFFICE_EDIT permission check and ETag conflict check all run before file_save::store.",
    ),
    (
        "server/src/http/handlers/editing_checkpoints.rs",
        "Bytes",
        "The body is the produced file itself (a DOCX, XLSX or PPTX package), raw bytes with no JSON to validate, exactly like the content upload of a file. The path, epoch, upToSeq and revision are validated through Query<Position>; CSRF, session, the 96 MiB body limit and the file permission check (UPDATE) still run, and the bytes go through the ordinary file save path with its quota and lock checks.",
    ),
    (
        "server/src/http/handlers/project_issues.rs",
        "Bytes",
        "Issue descriptions and comments are rich-text documents whose text runs such as \"Hallo \" and empty paragraphs are content, and patches tell an absent field from an explicit null so that a due date or an assignee can be cleared. Valid<T> and Request::json run TrimStrings and ConvertEmptyStringsToNull over every string of the body (laravel-rust-http-0.3.0/src/http/middleware/input.rs:82-100 and 147-156, src/validation/request.rs:43), which would strip the spaces of text runs, and the nested document tree has no paths that except() could name. The body is read with serde from the raw bytes, the CSRF, session and rate-limit middleware still run, and the validation lives in acloud-core with tests that assert the 422 codes.",
    ),
    (
        "server/src/http/handlers/project_transfer.rs",
        "Bytes",
        "The import body carries the text of a CSV file, where leading and trailing spaces and empty cells are content, and Valid<T> and Request::json run TrimStrings and ConvertEmptyStringsToNull over every string (laravel-rust-http-0.3.0/src/http/middleware/input.rs:82-100 and 147-156, src/validation/request.rs:43). IssueImportRequest also lives in crates/api, which must not depend on the framework, so it cannot derive FromInput. CSRF, session and rate-limit middleware still run, and acloud-core caps the size at 1 MiB and 1000 rows and validates every row.",
    ),
    (
        "server/src/http/handlers/project_worklogs.rs",
        "Bytes",
        "WorklogRequest lives in crates/api, which must not depend on the framework, so it cannot derive FromInput for Valid<T>, and an absent date must stay absent rather than null (laravel-rust-http-0.3.0/src/http/middleware/input.rs:147-156). CSRF, session and rate-limit middleware still run, and acloud-core validates the minutes, the date and the note and the tests assert the 422 codes.",
    ),
    (
        "server/src/http/handlers/project_rules.rs",
        "Bytes",
        "NewProjectRuleRequest lives in crates/api, which must not depend on the framework, so it cannot derive FromInput for Valid<T>; the comment text of a rule keeps its spaces and the optional status must stay absent rather than null (laravel-rust-http-0.3.0/src/http/middleware/input.rs:147-156). CSRF, session and rate-limit middleware still run, and acloud-core validates every field and the tests assert the 422 codes.",
    ),
    (
        "server/src/http/handlers/project_dashboard.rs",
        "Bytes",
        "NewGadgetRequest lives in crates/api, which must not depend on the framework, so it cannot derive FromInput for Valid<T>, and an absent group-by must stay absent rather than null (laravel-rust-http-0.3.0/src/http/middleware/input.rs:147-156). CSRF, session and rate-limit middleware still run, and acloud-core validates the title, kind, group and query and the tests assert the 422 codes.",
    ),
    (
        "server/src/http/handlers/project_work.rs",
        "Bytes",
        "Issue descriptions and comments are rich-text documents whose text runs such as \"Hallo \" and empty paragraphs are content, and patches tell an absent field from an explicit null so that a due date or an assignee can be cleared. Valid<T> and Request::json run TrimStrings and ConvertEmptyStringsToNull over every string of the body (laravel-rust-http-0.3.0/src/http/middleware/input.rs:82-100 and 147-156, src/validation/request.rs:43), which would strip the spaces of text runs, and the nested document tree has no paths that except() could name. The body is read with serde from the raw bytes, the CSRF, session and rate-limit middleware still run, and the validation lives in acloud-core with tests that assert the 422 codes.",
    ),
    (
        "server/src/http/handlers/projects_write.rs",
        "Bytes",
        "Issue descriptions and comments are rich-text documents whose text runs such as \"Hallo \" and empty paragraphs are content, and patches tell an absent field from an explicit null so that a due date or an assignee can be cleared. Valid<T> and Request::json run TrimStrings and ConvertEmptyStringsToNull over every string of the body (laravel-rust-http-0.3.0/src/http/middleware/input.rs:82-100 and 147-156, src/validation/request.rs:43), which would strip the spaces of text runs, and the nested document tree has no paths that except() could name. The body is read with serde from the raw bytes, the CSRF, session and rate-limit middleware still run, and the validation lives in acloud-core with tests that assert the 422 codes.",
    ),
    (
        "server/src/http/handlers/calendars.rs",
        "Bytes",
        "The calendar bodies are read with serde from the raw body, because Valid<T> and Request::json first run TrimStrings and ConvertEmptyStringsToNull over every field (laravel-rust-http-0.3.0/src/validation/request.rs:43 value.transform(), src/http/middleware/input.rs:148-152 turns an empty string into null), so an event could never clear its description or location. ConvertEmptyStringsToNull::except (input.rs:131-136) names exact paths, and participants and links are maps with dynamic keys, so their paths cannot be listed. FromInput also needs laravel derives on every nested type, but crates/api must not depend on the framework. The CSRF, session and rate-limit middleware still run; validation lives in acloud-core and the tests assert the 422 codes.",
    ),
    (
        "server/src/http/handlers/calendar_events.rs",
        "Bytes",
        "Same reason as calendars.rs: event text fields must keep an empty string as a real value, and the nested participant and link maps have dynamic paths that ConvertEmptyStringsToNull::except cannot name.",
    ),
    (
        "server/src/http/handlers/address_books.rs",
        "Bytes",
        "Same reason as calendars.rs: JSON bodies of the contacts interface are read with serde from the raw body so that an empty string stays a value (laravel-rust-http-0.3.0/src/validation/request.rs:43, src/http/middleware/input.rs:148-152).",
    ),
    (
        "server/src/http/handlers/contacts.rs",
        "Bytes",
        "Contact fields such as notes, nickname or an address line must be clearable with an empty string, but ConvertEmptyStringsToNull turns it into null for every field of Valid<T> and Request::json (input.rs:148-152); its except() names exact paths, and emails, phones and addresses are lists whose entries cannot be listed.",
    ),
    (
        "server/src/http/handlers/contact_transfers.rs",
        "Bytes",
        "The import body is a vCard file (text/vcard), not form or JSON input, so Valid<T>, Query<T> and Request::parse cannot read it (laravel docs/requests.md offers only fields and JSON); its size is limited by the LimitBody middleware on the route.",
    ),
    (
        "server/src/http/handlers/calendar_feeds.rs",
        "Bytes",
        "The subscription request is JSON read with serde like the other calendar handlers (its type lives in crates/api, which must not depend on the framework, so it cannot derive FromInput for Valid<T>), and the import body is the raw text of an .ics file, where leading spaces and empty lines are content that TrimStrings and ConvertEmptyStringsToNull would alter (laravel-rust-http-0.3.0/src/validation/request.rs:43, src/http/middleware/input.rs:147-156). CSRF, session and rate-limit middleware still run, the size is capped at 8 MiB and acloud-core validates every field; the tests assert the 422 codes.",
    ),
    (
        "server/src/http/handlers/calendar_settings.rs",
        "Bytes",
        "CalendarSettings lives in crates/api, which must not depend on the framework, so it cannot derive FromInput for Valid<T>; the second time zone must stay absent rather than an empty string turned into null (laravel-rust-http-0.3.0/src/http/middleware/input.rs:147-156). CSRF, session and rate-limit middleware still run, and acloud-core validates every field with tests that assert the 422 codes.",
    ),
    (
        "server/src/http/handlers/calendar_shares.rs",
        "Bytes",
        "Share requests are JSON read with serde from the raw body like the other calendar handlers (laravel-rust-http-0.3.0/src/validation/request.rs:43 and src/http/middleware/input.rs:148-152): Valid<T> would need the framework derive on the api types, which crates/api must not depend on.",
    ),
    (
        "server/src/http/handlers/contact_shares.rs",
        "Bytes",
        "Same reason as calendar_shares.rs: the share request types live in crates/api, which must not depend on the framework, and the body is parsed by serde from the raw bytes.",
    ),
    (
        "server/src/http/handlers/collection_shares.rs",
        "Bytes",
        "The shared helper of calendar_shares.rs and contact_shares.rs receives the raw body bytes for the same reason (api types without framework derives).",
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
            "server/src/http/handlers/calendars.rs",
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
