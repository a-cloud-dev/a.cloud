use crate::error::Result;
use crate::lex::{self, Kind, Token};
use crate::repo::{Repo, SourceFile, is_generated, is_vendored, line_of};
use crate::report::{Findings, Violation};

const PROBLEM: &str = "comment";
const FIX: &str = "delete it; if the code needs explaining, rename the item or extract a function so the code says it. Project knowledge belongs in AGENTS.md or docs/.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for file in repo.files("", &["rs"])? {
        if is_generated(&file.rel, &file.text) || is_vendored(&file.rel) {
            continue;
        }
        findings.scanned += 1;
        inspect(&file, &mut findings);
    }
    if findings.scanned == 0 {
        findings.skip("no Rust files exist yet");
    }
    Ok(findings)
}

fn inspect(file: &SourceFile, findings: &mut Findings) {
    match rust_comment_offsets(&file.text) {
        Ok(offsets) => {
            for offset in offsets {
                let line = line_of(&file.text, offset);
                findings.push(Violation::new(&file.rel, line, PROBLEM, FIX));
            }
        }
        Err(message) => findings.push(Violation::new(
            &file.rel,
            1,
            format!("cannot parse, so comments cannot be ruled out: {message}"),
            "fix the syntax error first",
        )),
    }
}

pub fn rust_comment_offsets(text: &str) -> std::result::Result<Vec<usize>, String> {
    let tokens = lex::tokens(text)?;
    let mut found = Vec::new();
    let mut cursor = 0;
    for token in &tokens {
        if token.start < cursor {
            cursor = cursor.max(token.end);
            continue;
        }
        gap_comments(text, cursor, token.start, &mut found);
        if is_doc_comment(text, token) {
            found.push(token.start);
        }
        cursor = token.end;
    }
    gap_comments(text, cursor, text.len(), &mut found);
    Ok(found)
}

fn is_doc_comment(text: &str, token: &Token) -> bool {
    matches!(token.kind, Kind::Punct('#'))
        && (text[token.start..].starts_with("//") || text[token.start..].starts_with("/*"))
}

fn gap_comments(text: &str, from: usize, to: usize, found: &mut Vec<usize>) {
    let gap = &text[from..to];
    let mut i = 0;
    while i < gap.len() {
        let rest = &gap[i..];
        if rest.starts_with("//") {
            found.push(from + i);
            i += rest.find('\n').unwrap_or(rest.len());
        } else if rest.starts_with("/*") {
            found.push(from + i);
            i += block_comment_len(rest);
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
}

fn block_comment_len(rest: &str) -> usize {
    let mut depth = 0usize;
    let mut i = 0;
    while i < rest.len() {
        if rest[i..].starts_with("/*") {
            depth += 1;
            i += 2;
        } else if rest[i..].starts_with("*/") {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return i;
            }
        } else {
            i += rest[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    rest.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn lines(text: &str) -> Vec<usize> {
        rust_comment_offsets(text)
            .unwrap()
            .into_iter()
            .map(|o| line_of(text, o))
            .collect()
    }

    #[test]
    fn rust_line_block_nested_and_doc_comments_are_found() {
        let source = "fn a() {} // one\n/* two /* nested */ */\n/// three\nfn b() {}\n//! four\n";
        assert_eq!(lines(source), [1, 2, 3, 5]);
    }

    #[test]
    fn rust_strings_urls_and_raw_strings_are_not_comments() {
        let source = "fn a() { let u = \"http://x\"; let r = r#\"// y /* z\"#; let c = '/'; }\n";
        assert!(lines(source).is_empty());
    }

    #[test]
    fn failing_fixture_names_file_and_line() {
        let dir = fixture(&[
            ("crates/core/src/lib.rs", "fn a() {}\n// hi\n"),
            ("server/resources/js/a.ts", "const a = 1; // hi\n"),
        ]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        let places: Vec<(&str, usize)> = findings
            .violations
            .iter()
            .map(|v| (v.file.as_str(), v.line))
            .collect();
        assert_eq!(places, [("crates/core/src/lib.rs", 2)]);
        assert!(findings.violations[0].fix.contains("rename"));
    }

    #[test]
    fn passing_fixture_is_clean_and_generated_files_are_exempt() {
        let dir = fixture(&[
            ("crates/core/src/lib.rs", "fn a() { let u = \"//x\"; }\n"),
            ("crates/core/src/gen.rs", "// @generated\nfn b() {}\n"),
            ("vendor/nkeys/src/lib.rs", "// upstream\nfn c() {}\n"),
        ]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert!(!findings.failed());
        assert!(findings.skipped.is_empty());
    }

    #[test]
    fn missing_rust_is_reported_as_skipped() {
        let dir = fixture(&[]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert_eq!(findings.skipped.len(), 1);
    }

    #[test]
    fn unparsable_rust_fails_instead_of_passing_silently() {
        let dir = fixture(&[("crates/core/src/lib.rs", "fn a() { \"\n")]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert!(findings.failed());
    }
}
