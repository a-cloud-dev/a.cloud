use std::collections::BTreeSet;

use crate::error::Result;
use crate::lex::{self, Token};
use crate::repo::Repo;
use crate::report::Findings;

use super::tables::writes;

const SOURCES: &str = "crates/apps/src";
const CASES: [&str; 3] = [
    "crates/core/tests/component_activation/who_may.rs",
    "crates/core/tests/component_activation/who_may_sources.rs",
    "crates/core/tests/component_activation/who_may/from_a_file.rs",
];
const ONLY_LOOKS: &str = "planned";
const WRITING: [&str; 4] = ["Tx", "Db", "PgPool", "PgExecutor"];
const HOLD: [&str; 2] = ["blobs", "hold"];

pub(super) struct Function {
    pub(super) name: String,
    pub(super) start: usize,
    pub(super) is_offered: bool,
    pub(super) takes: BTreeSet<String>,
    pub(super) calls: BTreeSet<String>,
    pub(super) uses: BTreeSet<String>,
    writes: bool,
}

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    if !repo.dir_exists(SOURCES) {
        findings.skip(format!("{SOURCES} does not exist"));
        return Ok(findings);
    }
    let mut tried = BTreeSet::new();
    for cases in CASES {
        tried.extend(called_in(&repo.read(cases)?.unwrap_or_default()));
    }
    let mut read = Vec::new();
    for file in repo.files(SOURCES, &["rs"])? {
        findings.scanned += 1;
        let tokens = lex::tokens(&file.text).unwrap_or_default();
        for offset in other_uses_of_files(&tokens) {
            findings.at(
                &file,
                offset,
                "apps uses more of acloud_files than blobs::hold",
                "import acloud_files::blobs::hold and nothing else; apps knows no files of people.",
            );
        }
        let functions = functions(repo, "crates/apps", &tokens)?;
        read.push((file, functions));
    }
    let writers = writers(read.iter().flat_map(|(_, functions)| functions));
    for (file, functions) in &read {
        for function in functions.iter().filter(|function| function.is_offered) {
            if let Some((problem, fix)) = judge(function, &writers, &tried) {
                let problem = format!("{} {problem}", function.name);
                findings.at(file, function.start, problem, fix);
            }
        }
    }
    super::rights_doors::judge(repo, &mut findings)?;
    super::app_door::judge(repo, &mut findings)?;
    Ok(findings)
}

fn judge(
    function: &Function,
    writers: &BTreeSet<String>,
    tried: &BTreeSet<String>,
) -> Option<(&'static str, &'static str)> {
    let changes = WRITING.iter().any(|kind| function.takes.contains(*kind));
    if super::app_door::DOORS.contains(&function.name.as_str()) {
        return None;
    }
    if !changes {
        let writes_unseen =
            function.takes.contains("PgConnection") && writers.contains(&function.name);
        return writes_unseen.then_some((
            "writes on a plain connection",
            "take &mut Tx and &By, and ask By::administering before the first write.",
        ));
    }
    if function.name == ONLY_LOOKS {
        return None;
    }
    if !function.takes.contains("By") {
        return Some((
            "changes or plans apps without saying who does it",
            "take &By and ask By::administering before anything else.",
        ));
    }
    (!tried.contains(&function.name)).then_some((
        "is missing in the table of who may change apps",
        "add a call to crates/core/tests/component_activation/who_may.rs.",
    ))
}

pub(super) fn writers<'a>(
    functions: impl Iterator<Item = &'a Function> + Clone,
) -> BTreeSet<String> {
    let writing = functions.clone().filter(|function| function.writes);
    let writing = writing.map(|function| function.name.clone()).collect();
    leading_to(functions, writing)
}

pub(super) fn leading_to<'a>(
    functions: impl Iterator<Item = &'a Function> + Clone,
    mut found: BTreeSet<String>,
) -> BTreeSet<String> {
    loop {
        let more: Vec<String> = functions
            .clone()
            .filter(|function| !found.contains(&function.name))
            .filter(|function| !function.calls.is_disjoint(&found))
            .map(|function| function.name.clone())
            .collect();
        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

pub(super) fn functions(repo: &Repo, root: &str, tokens: &[Token]) -> Result<Vec<Function>> {
    let statements = writing_constants(repo, root, tokens)?;
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if !token.is_ident("fn") {
            continue;
        }
        let Some((name, inputs, body)) = parts(tokens, index) else {
            continue;
        };
        let uses = names(body);
        let is_writing = !uses.is_disjoint(&statements)
            || uses.contains("append")
            || body.iter().any(is_writing_literal);
        found.push(Function {
            name: name.to_owned(),
            start: token.start,
            is_offered: is_offered(tokens, index),
            takes: names(inputs),
            calls: calls(body),
            uses: uses.clone(),
            writes: is_writing,
        });
    }
    Ok(found)
}

fn parts(tokens: &[Token], index: usize) -> Option<(&str, &[Token], &[Token])> {
    let name = tokens.get(index + 1)?.ident()?;
    let open = after_generics(tokens, index + 2)?;
    let close = lex::matching_close(tokens, open)?;
    let begin = close
        + tokens[close..]
            .iter()
            .position(|token| token.is_open('{'))?;
    let end = lex::matching_close(tokens, begin)?;
    Some((name, &tokens[open..close], &tokens[begin..end]))
}

fn after_generics(tokens: &[Token], from: usize) -> Option<usize> {
    let mut depth = 0usize;
    for index in from..tokens.len() {
        let token = &tokens[index];
        if depth == 0 && token.is_open('(') {
            return Some(index);
        }
        if token.is_punct('<') {
            depth += 1;
        } else if token.is_punct('>') && !tokens[index - 1].is_punct('-') {
            depth = depth.saturating_sub(1);
        }
    }
    None
}

fn is_offered(tokens: &[Token], index: usize) -> bool {
    index >= 2 && tokens[index - 1].is_ident("async") && tokens[index - 2].is_ident("pub")
}

fn writing_constants(repo: &Repo, root: &str, tokens: &[Token]) -> Result<BTreeSet<String>> {
    constants_writing(repo, root, tokens, |_| true)
}

pub(super) fn constants_writing(
    repo: &Repo,
    root: &str,
    tokens: &[Token],
    is_meant: impl Fn(&str) -> bool,
) -> Result<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    for (index, token) in tokens.iter().enumerate() {
        if !token.is_ident("const") {
            continue;
        }
        let Some(name) = tokens.get(index + 1).and_then(Token::ident) else {
            continue;
        };
        let value = tokens[index..]
            .iter()
            .take_while(|token| !token.is_punct(';'));
        for text in value.filter_map(Token::string_value) {
            let included = text.strip_prefix("../");
            let statement = match included {
                Some(rel) => repo.read(&format!("{root}/{rel}"))?.unwrap_or_default(),
                None => text,
            };
            let written = writes("statement.sql", &statement);
            if written.iter().any(|(table, _)| is_meant(table)) {
                found.insert(name.to_owned());
            }
        }
    }
    Ok(found)
}

fn is_writing_literal(token: &Token) -> bool {
    token
        .string_value()
        .is_some_and(|text| !writes("statement.sql", &text).is_empty())
}

fn names(tokens: &[Token]) -> BTreeSet<String> {
    tokens
        .iter()
        .filter_map(Token::ident)
        .map(str::to_owned)
        .collect()
}

fn called_in(text: &str) -> BTreeSet<String> {
    calls(&lex::tokens(text).unwrap_or_default())
}

fn calls(tokens: &[Token]) -> BTreeSet<String> {
    tokens
        .windows(2)
        .enumerate()
        .filter(|(index, pair)| pair[1].is_open('(') && !is_of_a_type(&tokens[..*index]))
        .filter_map(|(_, pair)| pair[0].ident().map(str::to_owned))
        .collect()
}

fn is_of_a_type(before: &[Token]) -> bool {
    match before {
        [.., dot] if dot.is_punct('.') => true,
        [.., owner, first, second] if first.is_punct(':') && second.is_punct(':') => owner
            .ident()
            .is_some_and(|name| name.starts_with(char::is_uppercase)),
        _ => false,
    }
}

fn other_uses_of_files(tokens: &[Token]) -> Vec<usize> {
    let is_hold = |index: usize| {
        let mut at = index;
        HOLD.iter().all(|wanted| {
            lex::after_colons(tokens, at).is_some_and(|next| {
                at = next;
                tokens[next].is_ident(wanted)
            })
        })
    };
    tokens
        .iter()
        .enumerate()
        .filter(|(index, token)| token.is_ident("acloud_files") && !is_hold(*index))
        .map(|(_, token)| token.start)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::found;

    fn problems(source: &str, cases: &str) -> Vec<String> {
        let files = [
            ("crates/apps/src/a.rs", source),
            (
                "crates/apps/sql/a.sql",
                "WITH gone AS (DELETE FROM plugins WHERE id = $1 RETURNING id) SELECT 1",
            ),
            (CASES[0], cases),
        ];
        found(run, &files)
            .violations
            .into_iter()
            .map(|violation| violation.problem)
            .collect()
    }

    #[test]
    fn a_writer_says_who_does_it_and_is_tried() {
        let good = "pub async fn turn(tx: &mut Tx, by: &By<'_>) {}";

        assert!(problems(good, "fn a() { turn(tx, by); }").is_empty());
        assert_eq!(
            problems(good, "fn a() {}"),
            ["turn is missing in the table of who may change apps"]
        );
        assert_eq!(
            problems("pub async fn plan(db: &Db) {}", "fn a() { plan(db); }"),
            ["plan changes or plans apps without saying who does it"]
        );
        assert_eq!(
            problems(
                "pub async fn all<F: Fn(i64) -> i64>(tx: &mut Tx, f: F) {}",
                ""
            ),
            ["all changes or plans apps without saying who does it"]
        );
        assert!(problems("pub async fn planned(db: &Db) {}", "").is_empty());
    }

    #[test]
    fn a_plain_connection_never_writes_not_even_through_others() {
        let source = "const GONE: &str = include_str!(\"../sql/a.sql\");
            pub async fn drop_app(c: &mut PgConnection) { inner(c).await }
            async fn inner(c: &mut PgConnection) { sqlx::query(GONE).execute(c).await }
            pub(super) async fn within(c: &mut PgConnection) { inner(c).await }
            pub async fn list(c: &mut PgConnection) { sqlx::query(\"SELECT 1\").await }";

        assert_eq!(
            problems(source, ""),
            ["drop_app writes on a plain connection"]
        );
    }

    #[test]
    fn a_reader_beside_a_writer_of_a_like_name_stays_a_reader() {
        let source = "const GONE: &str = include_str!(\"../sql/a.sql\");
            async fn connection(c: &mut PgConnection) { sqlx::query(GONE).execute(c).await }
            async fn new(c: &mut PgConnection) { connection(c).await }
            pub async fn list(c: &mut PgConnection) { Vec::new(); db.connection().await }
            pub async fn find(c: &mut PgConnection) { list(c).await }";

        assert!(problems(source, "").is_empty());
        let writer = source.replace("list(c)", "new(c)");
        assert_eq!(problems(&writer, ""), ["find writes on a plain connection"]);
    }

    #[test]
    fn of_files_only_the_hold_on_a_blob_is_used() {
        assert!(problems("use acloud_files::blobs::hold;", "").is_empty());
        for source in [
            "use acloud_files::blobs::{Blobs, hold};",
            "use acloud_files::Files;",
        ] {
            assert_eq!(
                problems(source, ""),
                ["apps uses more of acloud_files than blobs::hold"]
            );
        }
    }
}
