use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::apps::App;
use crate::error::{Result, read};

const OWN: &str = "README.md";
pub const ELSEWHERE: [(&str, &str); 2] = [
    ("plugins", "README.md"),
    ("organisation", "profile/README.md"),
];

pub fn missing(
    root: &Path,
    given: &BTreeMap<String, PathBuf>,
    apps: &[App],
) -> Result<Vec<String>> {
    let own = unnamed("README.md of a.cloud", &root.join(OWN), apps)?;
    let mut notes: Vec<String> = own.into_iter().collect();
    for (name, file) in ELSEWHERE {
        let place = format!("{file} of {name}");
        match given.get(name) {
            Some(folder) => notes.extend(unnamed(&place, &folder.join(file), apps)?),
            None => notes.push(format!("{place} was not looked at: give --{name} <folder>")),
        }
    }
    Ok(notes)
}

fn unnamed(place: &str, file: &Path, apps: &[App]) -> Result<Option<String>> {
    let text = read(file)?;
    let missing: Vec<&str> = apps
        .iter()
        .map(|app| app.name.as_str())
        .filter(|name| !is_named(&text, name))
        .collect();
    let said = format!("{place} does not name: {}", missing.join(", "));
    Ok((!missing.is_empty()).then_some(said))
}

fn is_named(text: &str, name: &str) -> bool {
    let is_free = |sign: Option<char>| !sign.is_some_and(char::is_alphanumeric);
    text.match_indices(name).any(|(at, _)| {
        let (before, after) = (&text[..at], &text[at + name.len()..]);
        is_free(before.chars().next_back()) && is_free(after.chars().next())
    })
}

#[cfg(test)]
mod tests {
    use super::is_named;

    #[test]
    fn only_the_whole_name_counts() {
        assert!(is_named("Mail, **Office** and PDF.", "Office"));
        assert!(!is_named("Mailbox and formats", "Mail"));
        assert!(!is_named("Forms", "Photos"));
    }
}
