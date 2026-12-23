use serde_json::Value;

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
    text.chars()
        .map(|c| {
            if c.is_control() && c.is_whitespace() {
                ' '
            } else {
                c
            }
        })
        .filter(|c| !c.is_control())
        .take(limit)
        .collect()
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
