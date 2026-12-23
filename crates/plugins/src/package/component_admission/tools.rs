use std::collections::{BTreeMap, BTreeSet};

use jsonschema::{PatternOptions, Validator};
use serde_json::Value;

use crate::error::{PluginError, Result};
use crate::manifest::PluginManifest;
use crate::manifest_sections::ToolSection;

pub const TOOLS_SCOPE: &str = "acloud:platform/assistant-tools";

const MAX_TOOLS: usize = 32;
const MAX_NAME: usize = 40;
const MAX_LISTED_NAME: usize = 64;
const MAX_ABOUT: usize = 300;
const MAX_LANGUAGES: usize = 16;
const MAX_SCHEMA: usize = 16 * 1024;
const MAX_INPUT: usize = 64 * 1024;
const MAX_DEPTH: usize = 32;
const MAX_PATTERN: usize = 1024 * 1024;

fn refused(reason: impl Into<String>) -> PluginError {
    PluginError::InvalidManifest(reason.into())
}

fn is_name(name: &str) -> bool {
    (1..=MAX_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn is_about(about: &BTreeMap<String, String>) -> bool {
    about.contains_key("en")
        && about.len() <= MAX_LANGUAGES
        && about.iter().all(|(language, text)| {
            language.len() == 2
                && !text.trim().is_empty()
                && text.chars().count() <= MAX_ABOUT
                && !text.chars().any(char::is_control)
        })
}

fn is_shallow(value: &Value, left: usize) -> bool {
    let below = |inner: &Value| left > 0 && is_shallow(inner, left - 1);
    match value {
        Value::Array(items) => items.iter().all(below),
        Value::Object(fields) => fields.values().all(below),
        _ => true,
    }
}

fn refers_outside(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(refers_outside),
        Value::Object(fields) => fields.iter().any(|(key, inner)| {
            let is_reference = key == "$ref" || key == "$dynamicRef";
            let leaves = inner.as_str().is_some_and(|to| !to.starts_with('#'));
            (is_reference && leaves) || refers_outside(inner)
        }),
        _ => false,
    }
}

fn validator(schema: &Value) -> std::result::Result<Validator, String> {
    jsonschema::options()
        .with_pattern_options(PatternOptions::regex().size_limit(MAX_PATTERN))
        .build(schema)
        .map_err(|error| error.to_string())
}

fn schema(tool: &ToolSection, files: &BTreeMap<String, Vec<u8>>) -> Result<Value> {
    let name = &tool.name;
    let wrong = |reason: &str| refused(format!("the input of tool {name} {reason}"));
    let file = files
        .get(&tool.input)
        .ok_or_else(|| wrong("is not in the package"))?;
    if file.len() > MAX_SCHEMA {
        return Err(wrong("is a schema of more than 16 KiB"));
    }
    let schema: Value = serde_json::from_slice(file).map_err(|_| wrong("is not JSON"))?;
    if schema["type"] != "object" {
        return Err(wrong("is a schema of type object"));
    }
    if !is_shallow(&schema, MAX_DEPTH) {
        return Err(wrong("is nested too deeply"));
    }
    if refers_outside(&schema) {
        return Err(wrong("refers to a schema outside itself"));
    }
    validator(&schema).map_err(|error| wrong(&format!("is no schema: {error}")))?;
    Ok(schema)
}

fn require_listable(manifest: &PluginManifest) -> Result<()> {
    let tools = &manifest.tools;
    let names: BTreeSet<&str> = tools.iter().map(|tool| tool.name.as_str()).collect();
    let fits = |name: &str| manifest.id.len() + 1 + name.len() <= MAX_LISTED_NAME;
    if tools.len() > MAX_TOOLS
        || names.len() != tools.len()
        || !names.iter().all(|name| is_name(name) && fits(name))
    {
        return Err(refused(
            "tools are 32 at most with unique names of a-z 0-9 _, 64 with the plugin id",
        ));
    }
    if !tools.iter().all(|tool| is_about(&tool.about)) {
        return Err(refused(
            "a tool says in English, and in 300 characters a language, what it does",
        ));
    }
    if tools.iter().any(|tool| tool.schema.is_some()) {
        return Err(refused("the schema of a tool stands in its input file"));
    }
    let asks = manifest
        .capabilities
        .scopes
        .iter()
        .any(|s| s == TOOLS_SCOPE);
    if !tools.is_empty() && !asks {
        return Err(refused(
            "a plugin with tools lists acloud:platform/assistant-tools in capabilities.scopes",
        ));
    }
    Ok(())
}

pub(super) fn admit(
    manifest: &mut PluginManifest,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    require_listable(manifest)?;
    let schemas = manifest
        .tools
        .iter()
        .map(|tool| schema(tool, files))
        .collect::<Result<Vec<_>>>()?;
    for (tool, schema) in manifest.tools.iter_mut().zip(schemas) {
        tool.schema = Some(schema);
    }
    Ok(())
}

pub fn check_tool_input(schema: &Value, input: &str) -> std::result::Result<(), String> {
    if input.len() > MAX_INPUT {
        return Err("the input is larger than 64 KiB".into());
    }
    let given: Value = serde_json::from_str(input).map_err(|_| "the input is not JSON")?;
    if !is_shallow(&given, MAX_DEPTH) {
        return Err("the input is nested too deeply".into());
    }
    validator(schema)?
        .validate(&given)
        .map_err(|error| format!("{}: {error}", error.instance_path()))
}
