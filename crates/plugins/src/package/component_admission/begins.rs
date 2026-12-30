use std::collections::BTreeSet;

use crate::error::{PluginError, Result};
use crate::manifest::PluginManifest;
use crate::{BeginsSection, Taken};

const FILES: &str = "acloud:platform/files";
const MAX_SECTIONS: usize = 8;
const MAX_FIELDS: usize = 12;
const MAX_WORD: usize = 32;
const MAX_PATH: usize = 200;
const MAX_NAME: usize = 60;

pub(super) fn require_sound(manifest: &PluginManifest, has_page: bool) -> Result<()> {
    let begins = &manifest.begins;
    if begins.is_empty() {
        return Ok(());
    }
    if !has_page {
        return Err(refused("needs a page"));
    }
    let words: BTreeSet<&str> = begins.iter().map(|one| one.what.as_str()).collect();
    if begins.len() > MAX_SECTIONS || words.len() < begins.len() {
        return Err(refused("8 [[begins]] at most, each with another `what`"));
    }
    if !begins.iter().all(is_begin) {
        return Err(refused(
            "each [[begins]] has a word, an icon, a path inside the app, names with `en` \
             and up to 12 fields, one of them for files",
        ));
    }
    let opens_files = |one: &BeginsSection| {
        one.file_field()
            .is_some_and(|(_, taken)| taken == Taken::Files)
    };
    let has_files = manifest.capabilities.scopes.iter().any(|one| one == FILES);
    if begins.iter().any(opens_files) && !has_files {
        return Err(refused("taking files needs acloud:platform/files"));
    }
    Ok(())
}

fn is_word(text: &str) -> bool {
    text.len() <= MAX_WORD
        && text.starts_with(|sign: char| sign.is_ascii_lowercase())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn is_what(text: &str) -> bool {
    text.split_once(':').map_or_else(
        || is_word(text),
        |(app, word)| is_word(app) && is_word(word),
    )
}

fn is_field(name: &str) -> bool {
    name.len() <= MAX_WORD
        && name.starts_with(|sign: char| sign.is_ascii_lowercase())
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn is_path(path: &str) -> bool {
    path.len() <= MAX_PATH
        && path.starts_with('/')
        && !path.contains("//")
        && !path.contains("..")
        && path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/_-.?=&".contains(&byte))
}

fn is_begin(one: &BeginsSection) -> bool {
    let is_name = |name: &String| (1..=MAX_NAME).contains(&name.chars().count());
    is_what(&one.what)
        && is_word(&one.icon)
        && is_path(&one.path)
        && one.names.contains_key("en")
        && one.names.values().all(is_name)
        && (1..=MAX_FIELDS).contains(&one.takes.len())
        && one.takes.keys().all(|name| is_field(name))
        && one.takes.values().filter(|taken| taken.is_file()).count() <= 1
        && one.needs.iter().all(|name| one.takes.contains_key(name))
}

fn refused(reason: &str) -> PluginError {
    PluginError::InvalidManifest(format!("what begins in an app: {reason}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event() -> BeginsSection {
        toml::from_str(
            r#"
            what = "event"
            icon = "calendar"
            path = "/?new=1"
            names = { en = "Create event" }
            takes = { title = "line", files = "files" }
            "#,
        )
        .expect("a section")
    }

    #[test]
    fn a_word_is_new_or_belongs_to_an_app() {
        for what in ["event", "voyage", "cases:case"] {
            assert!(is_what(what), "{what}");
        }
        for what in ["", "Event", "cases:", ":case", "a:b:c", "an event"] {
            assert!(!is_what(what), "{what}");
        }
    }

    #[test]
    fn a_path_stays_inside_the_app() {
        assert!(is_path("/") && is_path("/?new=1"));
        for path in ["", "new", "//other.example", "/../admin", "/a b", "/#x"] {
            assert!(!is_path(path), "{path}");
        }
    }

    #[test]
    fn one_field_holds_files_and_what_is_needed_is_taken() {
        let mut two = event();
        two.takes.insert("evidence".into(), Taken::Copies);
        let needing = BeginsSection {
            needs: vec!["people".into()],
            ..event()
        };

        assert!(is_begin(&event()));
        assert!(!is_begin(&two) && !is_begin(&needing));
    }
}
