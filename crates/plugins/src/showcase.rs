use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{PluginError, Result};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginRelease {
    pub version: String,
    #[serde(default)]
    pub date: Option<String>,
    pub entries: BTreeMap<String, Vec<String>>,
}

#[cfg(feature = "runtime")]
impl From<PluginRelease> for acloud_api::PluginReleaseView {
    fn from(entry: PluginRelease) -> Self {
        Self {
            version: entry.version,
            date: entry.date,
            entries: entry.entries,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RegistryMedia {
    pub icon: Option<String>,
    #[serde(default)]
    pub screenshots: Vec<String>,
    pub video: Option<String>,
}

impl RegistryMedia {
    pub fn path(&self, name: &str) -> Option<&str> {
        match name {
            "logo" => self.icon.as_deref(),
            "video" => self.video.as_deref(),
            _ => self
                .screenshots
                .get(name.strip_prefix("screenshot-")?.parse::<usize>().ok()?)
                .map(String::as_str),
        }
    }
}

pub fn preview_mime(path: &str) -> Option<&'static str> {
    if path.len() > 200
        || !path.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        })
    {
        return None;
    }
    match path.rsplit_once('.')?.1 {
        "svg" => Some("image/svg+xml"),
        "png" => Some("image/png"),
        "webp" => Some("image/webp"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "mp4" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        _ => None,
    }
}

fn locale_valid(locale: &str) -> bool {
    let mut parts = locale.split('-');
    parts.next().is_some_and(|language| {
        (2..=3).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_lowercase())
    }) && parts.all(|part| {
        (2..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
    }) && locale.len() <= 20
}

fn text_valid(text: &str, max_chars: usize) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= max_chars
        && !text.chars().any(|c| c.is_control() && c != '\n')
}

fn date_valid(date: &str) -> bool {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let digits = |values: &[u8]| {
        values.iter().try_fold(0_u32, |acc, &b| {
            b.is_ascii_digit().then(|| acc * 10 + u32::from(b - b'0'))
        })
    };
    let (Some(year), Some(month), Some(day)) = (
        digits(&bytes[..4]),
        digits(&bytes[5..7]),
        digits(&bytes[8..]),
    ) else {
        return false;
    };
    let max = match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return false,
    };
    year > 0 && (1..=max).contains(&day)
}

pub fn validate_showcase(
    descriptions: &BTreeMap<String, String>,
    changelog: &[PluginRelease],
) -> Result<()> {
    if descriptions.len() > 16
        || descriptions
            .iter()
            .any(|(locale, description)| !locale_valid(locale) || !text_valid(description, 2000))
    {
        return Err(PluginError::InvalidManifest(
            "invalid localized plugin descriptions".to_owned(),
        ));
    }
    let mut versions = BTreeSet::new();
    if changelog.len() > 30
        || changelog.iter().any(|release| {
            !text_valid(&release.version, 32)
                || release.version.chars().any(char::is_whitespace)
                || !versions.insert(release.version.as_str())
                || release
                    .date
                    .as_deref()
                    .is_some_and(|date| !date_valid(date))
                || release.entries.is_empty()
                || release.entries.len() > 16
                || release.entries.iter().any(|(locale, entries)| {
                    !locale_valid(locale)
                        || entries.is_empty()
                        || entries.len() > 25
                        || entries.iter().any(|entry| !text_valid(entry, 500))
                })
        })
    {
        return Err(PluginError::InvalidManifest(
            "invalid plugin changelog".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_locales_dates_and_media_paths() {
        let descriptions = BTreeMap::from([("en<script>".to_owned(), "text".to_owned())]);
        assert!(validate_showcase(&descriptions, &[]).is_err());
        let release = PluginRelease {
            version: "2.0.0".to_owned(),
            date: Some("2025-02-29".to_owned()),
            entries: BTreeMap::from([("de".to_owned(), vec!["Text".to_owned()])]),
        };
        assert!(validate_showcase(&BTreeMap::new(), &[release]).is_err());
        assert_eq!(preview_mime("assets/demo.mp4"), Some("video/mp4"));
        assert_eq!(preview_mime("assets/../../logo.svg"), None);
        assert_eq!(preview_mime("assets/demo.html"), None);
        assert_eq!(preview_mime("https://example.test/logo.svg"), None);
    }
}
