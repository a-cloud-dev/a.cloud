use crate::error::{Error, Result};
use serde::de::DeserializeOwned;

pub fn toml<T: DeserializeOwned>(rel: &str, text: &str) -> Result<T> {
    ::toml::from_str(text).map_err(|error| Error::new(format!("{rel}: {error}")))
}

pub fn json<T: DeserializeOwned>(rel: &str, text: &str) -> Result<T> {
    serde_json::from_str(text).map_err(|error| Error::new(format!("{rel}: {error}")))
}

pub fn line_of(text: &str, offset: usize) -> usize {
    let end = offset.min(text.len());
    text.as_bytes()[..end]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1
}

pub fn line_with(text: &str, needle: &str) -> usize {
    line_where(text, |line| line.contains(needle))
}

pub fn line_where(text: &str, is_meant: impl Fn(&str) -> bool) -> usize {
    text.lines().position(is_meant).map_or(1, |index| index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_of_counts_newlines_before_offset() {
        assert_eq!(line_of("a\nb\nc", 0), 1);
        assert_eq!(line_of("a\nb\nc", 4), 3);
    }

    #[test]
    fn a_needle_names_its_first_line_and_a_missing_one_the_top() {
        assert_eq!(line_with("a\nb = 1\nb = 2", "b"), 2);
        assert_eq!(line_with("a\nb", "z"), 1);
    }

    #[test]
    fn an_error_names_the_file() {
        let table = toml::<::toml::Table>("docs/a.toml", "a = ");
        assert!(table.unwrap_err().to_string().starts_with("docs/a.toml: "));
        let value = json::<serde_json::Value>("a.json", "{");
        assert!(value.unwrap_err().to_string().starts_with("a.json: "));
    }
}
