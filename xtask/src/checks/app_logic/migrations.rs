use std::collections::BTreeSet;

use super::rules::{self, Rules};
use crate::error::Result;
use crate::repo::Repo;

pub const HOME: &str = "crates/core/migrations/";

pub struct Tables {
    field: BTreeSet<String>,
    general: BTreeSet<String>,
}

pub fn is_migration(rel: &str) -> bool {
    rel.ends_with(".sql") && rel.split('/').any(|part| part == "migrations")
}

pub fn is_frozen(rules: &Rules, rel: &str) -> bool {
    rel.strip_prefix(HOME)
        .is_some_and(|name| rules.migrations.frozen.iter().any(|one| one == name))
}

pub fn tables(repo: &Repo, rules: &Rules) -> Result<Tables> {
    let mut tables = Tables {
        field: BTreeSet::new(),
        general: BTreeSet::new(),
    };
    for name in &rules.migrations.frozen {
        let rel = format!("{HOME}{name}");
        let created = created(&repo.read(&rel)?.unwrap_or_default());
        match rules.field_of(&rel) {
            Some(_) => tables.field.extend(created),
            None => tables.general.extend(created),
        }
    }
    Ok(tables)
}

pub fn growth<'a>(rules: &'a Rules, tables: &Tables, rel: &str, sql: &str) -> Option<&'a str> {
    let sql = without_comments(sql);
    let identifiers: Vec<String> = identifiers(&sql)
        .filter(|word| !tables.general.contains(word))
        .collect();
    let owner = |word: &String| {
        tables
            .field
            .contains(word)
            .then(|| rules::named_field(word).unwrap_or("calendar"))
    };
    let field = rules::named_field(rel)
        .or_else(|| identifiers.iter().find_map(owner))
        .or_else(|| identifiers.iter().find_map(|word| rules::named_field(word)))?;
    let only_removes = statements(&sql).all(|statement| removes_or_hands_over(&statement));
    (!only_removes).then(|| {
        rules
            .fields
            .get_key_value(field)
            .map_or("calendar", |(name, _)| name.as_str())
    })
}

fn identifiers(sql: &str) -> impl Iterator<Item = String> {
    sql.split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_'))
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
}

fn created(sql: &str) -> Vec<String> {
    let words: Vec<String> = identifiers(&without_comments(sql))
        .filter(|word| !matches!(word.as_str(), "if" | "not" | "exists"))
        .collect();
    words
        .windows(3)
        .filter(|found| found[0] == "create" && found[1] == "table")
        .map(|found| found[2].clone())
        .collect()
}

fn without_comments(sql: &str) -> String {
    sql.lines()
        .map(|line| {
            let outside_quotes = |at: &usize| line[..*at].matches('\'').count() % 2 == 0;
            let comment = line
                .match_indices("--")
                .map(|(at, _)| at)
                .find(outside_quotes);
            comment.map_or(line, |at| &line[..at])
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn statements(sql: &str) -> impl Iterator<Item = String> {
    let mut quoted = false;
    sql.split(move |letter| {
        quoted ^= letter == '\'';
        letter == ';' && !quoted
    })
    .map(str::trim)
    .filter(|statement| !statement.is_empty())
    .map(str::to_ascii_lowercase)
}

fn removes_or_hands_over(statement: &str) -> bool {
    let words: Vec<&str> = statement.split_whitespace().collect();
    match words.as_slice() {
        ["drop" | "delete" | "revoke", ..] => true,
        ["alter", .., "set", "schema", _] | ["alter", .., "owner", "to", _] => {
            !statement.contains(',')
        }
        _ => false,
    }
}
