use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{PluginError, Result};

pub const MAX_NAME: usize = 40;
pub const MAX_SUMMARY: usize = 120;
pub const MAX_DESCRIPTION: usize = 4000;
pub const MAX_SCREENSHOTS: usize = 8;
const MAX_LANGUAGE: usize = 8;

pub type Texts = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Screenshot {
    Described {
        file: String,
        #[serde(default)]
        alt: Texts,
    },
    Path(String),
}

impl Screenshot {
    pub fn file(&self) -> &str {
        match self {
            Self::Described { file, .. } | Self::Path(file) => file,
        }
    }

    pub fn alt(&self) -> Option<&Texts> {
        match self {
            Self::Described { alt, .. } => Some(alt),
            Self::Path(_) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangelogEntry {
    pub version: String,
    pub date: String,
    #[serde(default)]
    pub entries: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    #[serde(default)]
    pub names: Texts,
    #[serde(default)]
    pub summaries: Texts,
    #[serde(default)]
    pub descriptions: Texts,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub video: Option<String>,
    #[serde(default)]
    pub screenshots: Vec<Screenshot>,
    #[serde(default)]
    pub changelog: Vec<ChangelogEntry>,
}

impl Listing {
    pub fn parse(source: &str) -> Result<Self> {
        let listing: Self = toml::from_str(source).map_err(|error| refused(&error.to_string()))?;
        listing.check()?;
        Ok(listing)
    }

    pub fn check(&self) -> Result<()> {
        check_texts("names", &self.names, MAX_NAME)?;
        check_texts("summaries", &self.summaries, MAX_SUMMARY)?;
        check_texts("descriptions", &self.descriptions, MAX_DESCRIPTION)?;
        if self.screenshots.len() > MAX_SCREENSHOTS {
            return Err(refused("at most 8 screenshots"));
        }
        for screenshot in &self.screenshots {
            let Some(alt) = screenshot.alt() else {
                return Err(refused("a screenshot needs `file` and `alt`"));
            };
            check_texts("screenshots.alt", alt, MAX_SUMMARY)?;
        }
        let files = self.screenshots.iter().map(Screenshot::file);
        let mut files = files
            .chain(self.icon.as_deref())
            .chain(self.video.as_deref());
        if files.any(|file| !file.starts_with("assets/")) {
            return Err(refused("listing files live in `assets/`"));
        }
        if self.changelog.iter().any(|entry| !is_date(&entry.date)) {
            return Err(refused("changelog dates are written YYYY-MM-DD"));
        }
        Ok(())
    }
}

fn check_texts(field: &str, texts: &Texts, limit: usize) -> Result<()> {
    let is_fine = texts.iter().all(|(language, text)| {
        (2..=MAX_LANGUAGE).contains(&language.len()) && text.chars().count() <= limit
    });
    if is_fine {
        Ok(())
    } else {
        Err(refused(&format!("`{field}` allows {limit} characters")))
    }
}

fn refused(reason: &str) -> PluginError {
    PluginError::InvalidManifest(reason.to_owned())
}

fn is_date(text: &str) -> bool {
    text.len() == 10
        && text.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

pub fn localized<'a>(texts: &'a Texts, language: &str, fallback: &'a str) -> &'a str {
    texts
        .get(language)
        .or_else(|| texts.get("en"))
        .map_or(fallback, String::as_str)
}

#[derive(Clone, Copy, Debug)]
pub struct Highlightable<'a> {
    pub id: &'a str,
    pub is_installed: bool,
    pub changelog: &'a [ChangelogEntry],
}

pub fn highlight<'a>(
    named: Option<&str>,
    apps: &[Highlightable<'a>],
    today: &str,
) -> Option<&'a str> {
    let chosen = apps
        .iter()
        .find(|app| !app.is_installed && Some(app.id) == named);
    chosen
        .or_else(|| {
            apps.iter().min_by_key(|app| {
                (
                    app.is_installed,
                    Reverse(dated(app.changelog, today)),
                    app.id,
                )
            })
        })
        .map(|app| app.id)
}

fn dated<'a>(changelog: &'a [ChangelogEntry], today: &str) -> Option<&'a str> {
    let dates = changelog.iter().map(|entry| entry.date.as_str());
    if dates.clone().any(|date| !is_date(date) || date > today) {
        return None;
    }
    dates.max()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn released(date: &str) -> Vec<ChangelogEntry> {
        vec![ChangelogEntry {
            version: "1.0.0".to_owned(),
            date: date.to_owned(),
            entries: BTreeMap::new(),
        }]
    }

    fn app<'a>(id: &'a str, is_installed: bool, log: &'a [ChangelogEntry]) -> Highlightable<'a> {
        Highlightable {
            id,
            is_installed,
            changelog: log,
        }
    }

    #[test]
    fn the_registry_names_one_and_otherwise_the_newest_new_app_leads() {
        let (old, new) = (released("2026-01-01"), released("2026-06-01"));
        let apps = [
            app("b", false, &new),
            app("a", false, &new),
            app("c", false, &old),
        ];
        assert_eq!(highlight(Some("c"), &apps, "2026-12-01"), Some("c"));
        assert_eq!(highlight(Some("gone"), &apps, "2026-12-01"), Some("a"));
        assert_eq!(highlight(None, &[], "2026-12-01"), None);
    }

    #[test]
    fn installed_apps_and_future_dates_cannot_pin_themselves() {
        let (old, new) = (released("2026-01-01"), released("2026-06-01"));
        let future = released("2099-01-01");
        let apps = [
            app("installed", true, &new),
            app("pinned", false, &future),
            app("plain", false, &old),
        ];
        assert_eq!(
            highlight(Some("installed"), &apps, "2026-12-01"),
            Some("plain")
        );
        let all = [app("x", true, &old), app("y", true, &new)];
        assert_eq!(highlight(None, &all, "2026-12-01"), Some("y"));
    }

    #[test]
    fn listing_limits_are_enforced() {
        let long = Listing {
            names: Texts::from([("en".to_owned(), "n".repeat(MAX_NAME + 1))]),
            ..Listing::default()
        };
        assert!(long.check().is_err());
        let outside = Listing {
            icon: Some("docs/icon.svg".to_owned()),
            ..Listing::default()
        };
        assert!(outside.check().is_err());
        let bare = Listing {
            screenshots: vec![Screenshot::Path("assets/a.png".to_owned())],
            ..Listing::default()
        };
        assert!(bare.check().is_err());
        assert!(Listing::default().check().is_ok());
    }
}
