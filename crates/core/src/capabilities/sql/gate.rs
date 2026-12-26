use std::ops::ControlFlow;

use sqlparser::ast::{Expr, Statement, visit_expressions, visit_relations};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

use super::allow;
use super::lexer::{Kind, Token, tokens};
use crate::capabilities::CapabilityError;

pub(crate) const MAX_STATEMENT_BYTES: usize = 32 * 1024;
pub(crate) const MAX_MIGRATION_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Query,
    Schema { is_index: bool },
    Expression,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Checked {
    pub(crate) writes: bool,
}

fn refused(what: impl std::fmt::Display) -> CapabilityError {
    CapabilityError::Invalid(format!("statement refused: {what}"))
}

fn lexed(text: &str, limit: usize) -> Result<Vec<Token>, CapabilityError> {
    if text.len() > limit {
        return Err(CapabilityError::Limit("the statement is too long".into()));
    }
    tokens(text).map_err(refused)
}

fn check_names(tokens: &[Token]) -> Result<(), CapabilityError> {
    for token in tokens {
        let Some(name) = token.name().map(str::to_ascii_lowercase) else {
            continue;
        };
        let is_refused = allow::REFUSED_NAMES.contains(&name.as_str())
            || allow::REFUSED_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix));
        if is_refused {
            return Err(refused(format_args!("the name {name} is reserved")));
        }
    }
    Ok(())
}

fn closing(tokens: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        if token.is("(") {
            depth += 1;
        } else if token.is(")") {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

fn is_common_table(tokens: &[Token], name: usize) -> bool {
    let introduces = name.checked_sub(1).is_some_and(|before| {
        tokens[before].is(",") || matches!(tokens[before].keyword(), Some("with" | "recursive"))
    });
    let Some(close) = closing(tokens, name + 1) else {
        return false;
    };
    let after: Vec<Option<&str>> = tokens
        .iter()
        .skip(close + 1)
        .take(4)
        .map(|token| {
            if token.is("(") {
                Some("(")
            } else {
                token.keyword()
            }
        })
        .collect();
    introduces
        && matches!(
            after.as_slice(),
            [Some("as"), Some("("), ..]
                | [Some("as"), Some("materialized"), Some("("), ..]
                | [Some("as"), Some("not"), Some("materialized"), Some("(")]
        )
}

fn names_a_table(tokens: &[Token], name: usize, place: Place) -> bool {
    let Some(before) = name.checked_sub(1).and_then(|at| tokens[at].keyword()) else {
        return false;
    };
    match (before, place) {
        ("into" | "as", _) => true,
        ("table" | "exists" | "references" | "using", Place::Schema { .. }) => true,
        ("on", Place::Schema { is_index }) => is_index,
        _ => false,
    }
}

fn is_allowed_before_parenthesis(tokens: &[Token], name: usize, place: Place) -> bool {
    let token = &tokens[name];
    if name > 0 && tokens[name - 1].is(".") {
        return false;
    }
    let word = token.text.to_ascii_lowercase();
    let is_syntax = token.kind == Kind::Word
        && (allow::BEFORE_PARENTHESIS.contains(&word.as_str())
            || matches!(place, Place::Schema { .. })
                && allow::BEFORE_PARENTHESIS_IN_SCHEMA.contains(&word.as_str()));
    is_syntax
        || allow::FUNCTIONS.contains(&word.as_str())
        || names_a_table(tokens, name, place)
        || is_common_table(tokens, name)
}

fn check_calls(tokens: &[Token], place: Place) -> Result<(), CapabilityError> {
    for (index, pair) in tokens.windows(2).enumerate() {
        let is_call = pair[0].name().is_some() && pair[1].is("(");
        if is_call && !is_allowed_before_parenthesis(tokens, index, place) {
            return Err(refused(format_args!(
                "the function {} is not allowed",
                pair[0].text
            )));
        }
    }
    Ok(())
}

fn check_words(tokens: &[Token]) -> Result<(), CapabilityError> {
    for (index, token) in tokens.iter().enumerate() {
        let before = index.checked_sub(1).and_then(|at| tokens[at].keyword());
        if token.keyword() == Some("into") && !matches!(before, Some("insert" | "merge")) {
            return Err(refused("INTO creates a table"));
        }
        if token.is("::") {
            let target = tokens.get(index + 1).and_then(Token::keyword);
            if !target.is_some_and(|name| allow::CAST_TYPES.contains(&name)) {
                return Err(refused("the cast type is not allowed"));
            }
        }
    }
    Ok(())
}

fn parsed(text: &str) -> Result<Vec<Statement>, CapabilityError> {
    Parser::parse_sql(&PostgreSqlDialect {}, text).map_err(|_| refused("it cannot be parsed"))
}

fn check_tree(statement: &Statement) -> Result<(), CapabilityError> {
    let qualified = visit_relations(statement, |name| {
        if name.0.len() == 1 {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    });
    if qualified.is_break() {
        return Err(refused("tables are named without a schema"));
    }
    let cast = visit_expressions(statement, |expression| match expression {
        Expr::Cast { data_type, .. } if !is_cast_type(&data_type.to_string()) => {
            ControlFlow::Break(())
        }
        _ => ControlFlow::Continue(()),
    });
    if cast.is_break() {
        return Err(refused("the cast type is not allowed"));
    }
    Ok(())
}

fn is_cast_type(written: &str) -> bool {
    let lower = written.to_ascii_lowercase();
    let first = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or_default();
    allow::CAST_TYPES.contains(&first)
}

fn check_tokens(tokens: &[Token], place: Place) -> Result<(), CapabilityError> {
    check_names(tokens)?;
    check_calls(tokens, place)?;
    check_words(tokens)
}

pub(crate) fn statement(text: &str) -> Result<Checked, CapabilityError> {
    let tokens = lexed(text, MAX_STATEMENT_BYTES)?;
    let first = tokens.first().and_then(Token::keyword);
    if !matches!(
        first,
        Some("select" | "insert" | "update" | "delete" | "merge" | "with")
    ) {
        return Err(refused("only SELECT, INSERT, UPDATE, DELETE and MERGE"));
    }
    if tokens.iter().any(|token| token.is(";")) {
        return Err(refused("one statement without a semicolon"));
    }
    check_tokens(&tokens, Place::Query)?;
    let statements = parsed(text)?;
    let [found] = statements.as_slice() else {
        return Err(refused("exactly one statement"));
    };
    if !matches!(
        found,
        Statement::Query(_)
            | Statement::Insert(_)
            | Statement::Update(_)
            | Statement::Delete(_)
            | Statement::Merge(_)
    ) {
        return Err(refused("this statement kind is not allowed"));
    }
    check_tree(found)?;
    let writes = tokens.iter().any(|token| {
        matches!(
            token.keyword(),
            Some("insert" | "update" | "delete" | "merge")
        )
    });
    Ok(Checked { writes })
}

pub(crate) fn expression(text: &str) -> Result<(), CapabilityError> {
    check_tokens(&lexed(text, MAX_STATEMENT_BYTES)?, Place::Expression)
}

fn split(text: &str) -> Result<Vec<&str>, CapabilityError> {
    let tokens = lexed(text, MAX_MIGRATION_BYTES)?;
    Ok(tokens
        .split(|token| token.is(";"))
        .filter_map(|part| Some(&text[part.first()?.start..part.last()?.end]))
        .collect())
}

fn check_ownership(tokens: &[Token]) -> Result<(), CapabilityError> {
    let found = tokens
        .iter()
        .filter_map(Token::keyword)
        .find(|word| allow::REFUSED_IN_SCHEMA.contains(word));
    match found {
        Some(word) => Err(refused(format_args!("{word} belongs to the platform"))),
        None => Ok(()),
    }
}

fn migration_statement(text: &str) -> Result<(), CapabilityError> {
    let tokens = lexed(text, MAX_MIGRATION_BYTES)?;
    let words: Vec<&str> = tokens.iter().filter_map(Token::keyword).take(3).collect();
    let place = match words.as_slice() {
        ["create", "index", ..] | ["create", "unique", "index"] => Place::Schema { is_index: true },
        ["create" | "alter", "table", ..]
        | ["alter", "index", ..]
        | ["drop", "table" | "index", ..] => Place::Schema { is_index: false },
        ["insert" | "update" | "delete" | "with", ..] => Place::Query,
        _ => return Err(refused("this statement kind is not allowed in a migration")),
    };
    check_tokens(&tokens, place)?;
    if matches!(place, Place::Schema { .. }) {
        check_ownership(&tokens)?;
    }
    let statements = parsed(text)?;
    let [found] = statements.as_slice() else {
        return Err(refused("exactly one statement"));
    };
    check_tree(found)
}

pub(crate) fn migration_statements(text: &str) -> Result<Vec<Statement>, CapabilityError> {
    let mut statements = Vec::new();
    for statement in migration(text)? {
        statements.extend(parsed(statement)?);
    }
    Ok(statements)
}

pub(crate) fn migration(text: &str) -> Result<Vec<&str>, CapabilityError> {
    let statements = split(text)?;
    statements
        .iter()
        .try_for_each(|statement| migration_statement(statement))?;
    Ok(statements)
}

#[cfg(test)]
mod tests;
