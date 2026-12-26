use crate::lex::{Token, after_colons, matching_close};
use crate::repo::SourceFile;
use crate::report::Findings;

const SQL_FIX: &str = "move the query into the crate that owns the table as a function and call that function; SQL lives only in the crates AGENTS.md names for it.";
const SQL_VERBS: &[&str] = &[
    "SELECT ",
    "INSERT INTO ",
    "UPDATE ",
    "DELETE FROM ",
    "CREATE TABLE ",
    "ALTER TABLE ",
    "DROP TABLE ",
];
const RAW_SQL_NAMES: &[&str] = &["raw_sql", "QueryBuilder"];

pub fn check(file: &SourceFile, tokens: &[Token], findings: &mut Findings) {
    for (index, token) in tokens.iter().enumerate() {
        if let Some(name) = sqlx_query_use(tokens, index) {
            findings.at(
                file,
                token.start,
                format!("`sqlx::{name}` outside the crates that own tables"),
                SQL_FIX,
            );
        }
        if let Some(literal) = token.string_value()
            && SQL_VERBS.iter().any(|verb| {
                literal.trim_start().starts_with(verb) && literal.trim().len() > verb.len()
            })
        {
            findings.at(
                file,
                token.start,
                "SQL statement in a string literal outside the crates that own tables",
                SQL_FIX,
            );
        }
    }
}

fn sqlx_query_use(tokens: &[Token], index: usize) -> Option<String> {
    if !tokens[index].is_ident("sqlx") {
        return None;
    }
    let next = after_colons(tokens, index)?;
    if let Some(name) = tokens[next].ident() {
        return is_query_name(name).then(|| name.to_owned());
    }
    if tokens[next].is_open('{') {
        let close = matching_close(tokens, next)?;
        return tokens[next..close]
            .iter()
            .filter_map(Token::ident)
            .find(|name| is_query_name(name))
            .map(str::to_owned);
    }
    None
}

fn is_query_name(name: &str) -> bool {
    name.starts_with("query") || RAW_SQL_NAMES.contains(&name)
}
