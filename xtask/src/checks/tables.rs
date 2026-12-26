use std::collections::{BTreeMap, BTreeSet};

use crate::error::Result;
use crate::lex;
use crate::repo::{Repo, line_of};
use crate::report::{Findings, Violation};

pub const SQL_OWNERS: [&str; 6] = [
    "crates/base",
    "crates/files",
    "crates/people",
    "crates/store",
    "crates/search",
    "crates/core",
];
const LIST: &str = "tables.toml";
const WRITES: [&str; 3] = ["INSERT INTO ", "UPDATE ", "DELETE FROM "];
const NOT_SHIPPED: [&str; 4] = ["/migrations/", "/tests/", "/tests.rs", "/src/testing"];

const SHARES: &str = "sharing still writes from the core; step 6 of files moves it to crates/files";
const TEAMS: &str =
    "team folders still write from the core; step 7 of files moves them to crates/files";
const HOMES: &str = "making and handing over a home still writes from the core; step 8 of files moves it to crates/files";

const EXCEPTIONS: [Exception; 19] = [
    Exception::new(
        "crates/core/sql/files/account_empty_root.sql",
        "nodes",
        HOMES,
    ),
    Exception::new(
        "crates/core/sql/files/account_reown_nodes.sql",
        "nodes",
        HOMES,
    ),
    Exception::new(
        "crates/core/sql/files/account_reown_shares.sql",
        "shares",
        HOMES,
    ),
    Exception::new(
        "crates/core/sql/files/account_reown_versions.sql",
        "versions",
        HOMES,
    ),
    Exception::new("crates/core/sql/files/account_reparent.sql", "nodes", HOMES),
    Exception::new("crates/core/sql/files/bump_chain.sql", "nodes", HOMES),
    Exception::new(
        "crates/core/sql/files/drop_oldest_versions.sql",
        "versions",
        HOMES,
    ),
    Exception::new("crates/core/sql/files/insert_dir.sql", "nodes", HOMES),
    Exception::new(
        "crates/core/sql/files/transfer_counts.sql",
        "file_counts",
        HOMES,
    ),
    Exception::new("crates/core/src/files/homes.rs", "nodes", HOMES),
    Exception::new("crates/core/sql/shares/delete.sql", "shares", SHARES),
    Exception::new(
        "crates/core/sql/shares/delete_user_share.sql",
        "shares",
        SHARES,
    ),
    Exception::new("crates/core/sql/shares/expire.sql", "shares", SHARES),
    Exception::new("crates/core/sql/shares/insert.sql", "shares", SHARES),
    Exception::new(
        "crates/core/sql/shares/prune_resharers.sql",
        "shares",
        SHARES,
    ),
    Exception::new("crates/core/sql/shares/update.sql", "shares", SHARES),
    Exception::new("crates/core/src/shares/write.rs", "shares", SHARES),
    Exception::new("crates/core/src/teams/write.rs", "nodes", TEAMS),
    Exception::new("crates/core/src/teams/write.rs", "shares", TEAMS),
];

struct Exception {
    file: &'static str,
    table: &'static str,
    reason: &'static str,
}

impl Exception {
    const fn new(file: &'static str, table: &'static str, reason: &'static str) -> Self {
        Self {
            file,
            table,
            reason,
        }
    }
}

type Owners = BTreeMap<String, String>;

pub fn run(repo: &Repo) -> Result<Findings> {
    check(repo, &EXCEPTIONS)
}

fn check(repo: &Repo, exceptions: &[Exception]) -> Result<Findings> {
    let mut findings = Findings::default();
    let owners = owners(repo, &mut findings)?;
    if owners.is_empty() {
        findings.skip("no crate has a tables.toml");
        return Ok(findings);
    }
    let mut written = BTreeSet::new();
    let mut unused: Vec<&Exception> = exceptions.iter().collect();
    for dir in SQL_OWNERS {
        for file in repo.files(dir, &["rs", "sql"])? {
            if NOT_SHIPPED.iter().any(|part| file.rel.contains(part)) {
                continue;
            }
            findings.scanned += 1;
            for (table, offset) in writes(&file.rel, &file.text) {
                let excepted = |one: &&Exception| one.file == file.rel && one.table == table;
                if exceptions.iter().any(|one| excepted(&one)) {
                    unused.retain(|one| !excepted(one));
                    continue;
                }
                let line = line_of(&file.text, offset);
                judge(dir, &table, &owners, (&file.rel, line), &mut findings);
                written.insert(table);
            }
        }
    }
    for one in unused {
        findings.push(Violation::new(
            one.file,
            1,
            format!("does not write the table {} any more", one.table),
            format!("remove its exception from this check: {}.", one.reason),
        ));
    }
    for (table, dir) in &owners {
        if !written.contains(table) {
            findings.push(Violation::new(
                format!("{dir}/{LIST}"),
                1,
                format!("nothing writes the table {table}"),
                "remove it from the list, or name the crate that writes it.",
            ));
        }
    }
    Ok(findings)
}

fn owners(repo: &Repo, findings: &mut Findings) -> Result<Owners> {
    let mut owners = Owners::new();
    for dir in SQL_OWNERS {
        let rel = format!("{dir}/{LIST}");
        let Some(text) = repo.read(&rel)? else {
            continue;
        };
        let modules: BTreeMap<String, Vec<String>> = match toml::from_str(&text) {
            Ok(modules) => modules,
            Err(error) => {
                findings.push(Violation::new(
                    &rel,
                    1,
                    format!("cannot be read: {error}"),
                    "list the tables of each module as module = [\"table\"].",
                ));
                continue;
            }
        };
        for table in modules.into_values().flatten() {
            if let Some(other) = owners.insert(table.clone(), dir.to_owned()) {
                findings.push(Violation::new(
                    &rel,
                    1,
                    format!("the table {table} is listed twice, also in {other}"),
                    "a table has one owner: remove it from one list.",
                ));
            }
        }
    }
    Ok(owners)
}

fn judge(
    dir: &str,
    table: &str,
    owners: &Owners,
    (rel, line): (&str, usize),
    findings: &mut Findings,
) {
    match owners.get(table) {
        Some(owner) if owner == dir => {}
        Some(owner) => findings.push(Violation::new(
            rel,
            line,
            format!("{dir} writes the table {table}, which belongs to {owner}"),
            "call a function of the owner that writes it; reading is allowed.",
        )),
        None => findings.push(Violation::new(
            rel,
            line,
            format!("no tables.toml names an owner of the table {table}"),
            "add it to the tables.toml of the crate that writes it.",
        )),
    }
}

fn writes(rel: &str, text: &str) -> Vec<(String, usize)> {
    if rel.ends_with(".sql") {
        return written_in(text)
            .into_iter()
            .map(|(table, at)| (table.to_owned(), at))
            .collect();
    }
    let tokens = lex::tokens(text).unwrap_or_default();
    let mut found = Vec::new();
    for token in &tokens {
        let Some(literal) = token.string_value() else {
            continue;
        };
        for (table, _) in written_in(&literal) {
            found.push((table.to_owned(), token.start));
        }
    }
    found
}

fn written_in(sql: &str) -> Vec<(&str, usize)> {
    let mut found = Vec::new();
    for verb in WRITES {
        for (at, _) in sql.match_indices(verb) {
            let rest = sql[at + verb.len()..].trim_start();
            let rest = rest.strip_prefix("public.").unwrap_or(rest);
            let end = rest
                .find(|one: char| !(one.is_ascii_lowercase() || one.is_ascii_digit() || one == '_'))
                .unwrap_or(rest.len());
            if end > 0 && !rest[end..].starts_with(['.', '{']) {
                found.push((&rest[..end], at));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const FILES: (&str, &str) = ("crates/files/tables.toml", "locks = [\"node_locks\"]\n");
    const OWN: (&str, &str) = (
        "crates/files/src/locks.rs",
        "const A: &str = \"DELETE FROM node_locks WHERE id = $1\";\n",
    );

    fn problems(files: &[(&str, &str)]) -> Vec<(String, usize)> {
        excepting(&[], files)
    }

    fn excepting(exceptions: &[Exception], files: &[(&str, &str)]) -> Vec<(String, usize)> {
        let dir = fixture(files);
        check(&Repo::new(dir.path()), exceptions)
            .unwrap()
            .violations
            .into_iter()
            .map(|found| (found.file, found.line))
            .collect()
    }

    #[test]
    fn the_owner_writes_and_others_read() {
        let reader = (
            "crates/core/sql/read.sql",
            "(SELECT 1 FROM node_locks FOR UPDATE SKIP LOCKED)",
        );
        assert!(problems(&[FILES, OWN, reader]).is_empty());
    }

    #[test]
    fn a_write_outside_the_owner_fails_in_rust_and_in_sql() {
        let rust = (
            "crates/core/src/a.rs",
            "\nconst A: &str = \"UPDATE node_locks SET a = 1\";\n",
        );
        let sql = (
            "crates/core/sql/a.sql",
            "WITH x AS (SELECT 1)\nINSERT INTO node_locks (a) SELECT 1",
        );
        assert_eq!(
            problems(&[FILES, OWN, rust, sql]),
            [
                ("crates/core/sql/a.sql".to_owned(), 2),
                ("crates/core/src/a.rs".to_owned(), 2),
            ]
        );
    }

    #[test]
    fn a_named_exception_passes_and_fails_once_it_is_unused() {
        const COPY: Exception = Exception {
            file: "crates/core/sql/copy.sql",
            table: "node_locks",
            reason: "one statement",
        };
        let copy = (
            COPY.file,
            "WITH x AS (SELECT 1)\nINSERT INTO node_locks (a) SELECT 1",
        );
        assert!(excepting(&[COPY], &[FILES, OWN, copy]).is_empty());
        assert_eq!(
            excepting(&[COPY], &[FILES, OWN]),
            [(COPY.file.to_owned(), 1)]
        );
    }

    #[test]
    fn a_table_without_an_owner_or_with_two_or_without_a_writer_fails() {
        let nobody = (
            "crates/core/src/a.rs",
            "const A: &str = \"DELETE FROM lost\";\n",
        );
        assert_eq!(problems(&[FILES, OWN, nobody]).len(), 1);
        let twice = ("crates/core/tables.toml", "x = [\"node_locks\"]\n");
        assert!(!problems(&[FILES, OWN, twice]).is_empty());
        assert_eq!(problems(&[FILES]).len(), 1);
    }

    #[test]
    fn migrations_and_tests_are_free() {
        let migration = (
            "crates/core/migrations/1.sql",
            "WITH x AS (SELECT 1) UPDATE node_locks SET a = 1",
        );
        let test = (
            "crates/core/tests/a.rs",
            "const A: &str = \"UPDATE node_locks SET a = 1\";\n",
        );
        assert!(problems(&[FILES, OWN, migration, test]).is_empty());
    }
}
