use std::collections::BTreeMap;

use serde::Deserialize;

use crate::error::{Error, Result};

pub const LIST: &str = "docs/app-logic.toml";

const FIELDS: &[(&str, &[&str])] = &[
    ("mail", &["mail", "imap", "smtp", "sieve", "dkim"]),
    ("chat", &["chat", "matrix"]),
    ("calls", &["call", "rtc", "livekit"]),
    (
        "calendar",
        &["calendar", "caldav", "ical", "scheduling", "freebusy"],
    ),
    ("contacts", &["contact", "carddav", "vcard", "addressbook"]),
];

#[derive(Debug, Default, Deserialize)]
pub struct Field {
    pub lines: usize,
    #[serde(default)]
    pub paths: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Migrations {
    #[serde(default)]
    pub frozen: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Rules {
    #[serde(default)]
    pub migrations: Migrations,
    #[serde(default)]
    pub general: BTreeMap<String, String>,
    #[serde(flatten)]
    pub fields: BTreeMap<String, Field>,
}

impl Rules {
    pub fn parse(text: &str) -> Result<Self> {
        toml::from_str(text).map_err(|error| Error::new(format!("{LIST}: {error}")))
    }

    pub fn field_of(&self, rel: &str) -> Option<&str> {
        self.fields
            .iter()
            .flat_map(|(name, field)| field.paths.iter().map(move |path| (name, path)))
            .filter(|(_, pattern)| matches(pattern, rel))
            .max_by_key(|(_, pattern)| pattern.len() - pattern.matches('*').count())
            .map(|(name, _)| name.as_str())
    }
}

fn matches(pattern: &str, rel: &str) -> bool {
    if pattern.ends_with('/') {
        return matches(&format!("{pattern}*"), rel);
    }
    let mut parts = pattern.split('*');
    let Some(mut rest) = parts.next().and_then(|first| rel.strip_prefix(first)) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else {
        return rest.is_empty();
    };
    for part in parts {
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last)
}

pub fn named_field(rel: &str) -> Option<&'static str> {
    let words = words(rel);
    FIELDS
        .iter()
        .find(|(_, names)| {
            words.iter().any(|word| {
                names
                    .iter()
                    .any(|name| word == name || word.strip_suffix('s') == Some(name))
            })
        })
        .map(|(field, _)| *field)
}

fn words(rel: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut after_lowercase = false;
    for letter in rel.chars() {
        let boundary = !letter.is_ascii_alphanumeric();
        if boundary || (letter.is_ascii_uppercase() && after_lowercase) {
            words.push(String::new());
        }
        if !boundary && let Some(word) = words.last_mut() {
            word.push(letter.to_ascii_lowercase());
        }
        after_lowercase = letter.is_ascii_lowercase() || letter.is_ascii_digit();
    }
    words.retain(|word| !word.is_empty());
    words
}

pub fn is_counted(rel: &str) -> bool {
    let mut parts: Vec<&str> = rel.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    let stem = name.split('.').next().unwrap_or_default();
    let test_folder = parts.iter().any(|part| {
        matches!(
            *part,
            "tests" | "e2e" | "__tests__" | "fixtures" | "fuzz" | "testing"
        )
    });
    let test_file = name.contains(".test.")
        || name.contains(".spec.")
        || stem.ends_with("_tests")
        || matches!(stem, "tests" | "testing" | "test-setup");
    !test_folder && !test_file
}

pub fn lines_without_tests(rel: &str, text: &str) -> usize {
    let all = text.lines().count();
    if !rel.ends_with(".rs") {
        return all;
    }
    let Ok(file) = syn::parse_file(text) else {
        return all;
    };
    let tests: usize = file.items.iter().filter_map(test_module_lines).sum();
    all.saturating_sub(tests)
}

fn test_module_lines(item: &syn::Item) -> Option<usize> {
    let syn::Item::Mod(module) = item else {
        return None;
    };
    let for_tests = module.attrs.iter().find(|attribute| {
        attribute.path().is_ident("cfg")
            && attribute
                .parse_args::<syn::Ident>()
                .is_ok_and(|ident| ident == "test")
    })?;
    let first = for_tests.pound_token.span.start().line;
    let last = match (&module.content, &module.semi) {
        (Some((brace, _)), _) => brace.span.close().end().line,
        (None, Some(semi)) => semi.span.end().line,
        (None, None) => first,
    };
    Some(last + 1 - first)
}
