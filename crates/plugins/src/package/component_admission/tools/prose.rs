use serde_json::Value;

use crate::hidden::{has_hidden, without_hidden};

const DATA: &[&str] = &["const", "enum", "default", "examples"];
const NAMED_SCHEMAS: &[&str] = &[
    "properties",
    "patternProperties",
    "$defs",
    "definitions",
    "dependentSchemas",
];
const PROSE: &[&str] = &["description", "title", "$comment"];

fn tidied(text: &str, limit: usize) -> String {
    let spaced: String = text
        .chars()
        .map(|c| {
            if c.is_control() && c.is_whitespace() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let capped: String = without_hidden(&spaced).chars().take(limit).collect();
    without_hidden(&capped)
}

fn is_clean(text: &str) -> bool {
    !has_hidden(&text.replace(['\n', '\r', '\t'], "."))
}

pub(super) fn holds_hidden(value: &Value) -> bool {
    match value {
        Value::String(text) => !is_clean(text),
        Value::Array(items) => items.iter().any(holds_hidden),
        Value::Object(fields) => fields
            .iter()
            .any(|(key, value)| !is_clean(key) || holds_hidden(value)),
        _ => false,
    }
}

fn keyword(key: &str, value: &mut Value, limit: usize) {
    if DATA.contains(&key) {
        return;
    }
    match value {
        Value::String(text) if PROSE.contains(&key) => *text = tidied(text, limit),
        Value::Object(named) if NAMED_SCHEMAS.contains(&key) => {
            named.values_mut().for_each(|schema| tidy(schema, limit));
        }
        _ => tidy(value, limit),
    }
}

pub(super) fn tidy(schema: &mut Value, limit: usize) {
    match schema {
        Value::Object(fields) => fields
            .iter_mut()
            .for_each(|(key, value)| keyword(key, value, limit)),
        Value::Array(items) => items.iter_mut().for_each(|item| tidy(item, limit)),
        _ => {}
    }
}
