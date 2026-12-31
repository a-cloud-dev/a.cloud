use std::collections::BTreeMap;

use acloud_base::hidden::without_hidden;
use serde::{Deserialize, Serialize};

const MOST: usize = 2_000;
const LONGEST_VERSION: usize = 64;
const LONGEST_REASON: usize = 500;
const LANGUAGES: [&str; 2] = ["en", "de"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Written", into = "Written")]
pub struct WithdrawnEntry {
    pub id: String,
    pub versions: Option<Vec<String>>,
    pub stops: bool,
    pub reasons: BTreeMap<String, String>,
}

impl WithdrawnEntry {
    pub fn covers(&self, app: &str, version: &str) -> bool {
        let versions = self.versions.as_ref();
        self.id == app && versions.is_none_or(|named| named.iter().any(|one| one == version))
    }
}

#[derive(Serialize, Deserialize)]
struct Written {
    id: String,
    versions: Versions,
    action: Action,
    #[serde(default)]
    reason: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Versions {
    Every(Every),
    Some(Vec<String>),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Every {
    All,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Stop,
    #[serde(other)]
    Warn,
}

fn is_version(version: &str) -> bool {
    (1..=LONGEST_VERSION).contains(&version.len())
        && version.bytes().all(|byte| byte.is_ascii_graphic())
}

impl TryFrom<Written> for WithdrawnEntry {
    type Error = String;

    fn try_from(written: Written) -> Result<Self, Self::Error> {
        let versions = match written.versions {
            Versions::Every(Every::All) => None,
            Versions::Some(versions)
                if versions.is_empty() || !versions.iter().all(|one| is_version(one)) =>
            {
                return Err(format!("the withdrawal of {} names no version", written.id));
            }
            Versions::Some(versions) => Some(versions),
        };
        let mut reason = written.reason;
        let reasons = LANGUAGES.iter().filter_map(|language| {
            let text = reason.remove(*language)?;
            let shown: String = without_hidden(&text).chars().take(LONGEST_REASON).collect();
            (!shown.trim().is_empty()).then(|| ((*language).to_owned(), shown))
        });
        Ok(Self {
            reasons: reasons.collect(),
            stops: matches!(written.action, Action::Stop),
            id: written.id,
            versions,
        })
    }
}

impl From<WithdrawnEntry> for Written {
    fn from(entry: WithdrawnEntry) -> Self {
        Self {
            id: entry.id,
            versions: entry
                .versions
                .map_or(Versions::Every(Every::All), Versions::Some),
            action: if entry.stops {
                Action::Stop
            } else {
                Action::Warn
            },
            reason: entry.reasons,
        }
    }
}

pub(super) fn is_too_much(entries: &[WithdrawnEntry]) -> bool {
    let named = |entry: &WithdrawnEntry| entry.versions.as_ref().map_or(1, Vec::len);
    entries.iter().map(named).sum::<usize>() > MOST
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::WithdrawnEntry;

    fn read(entry: Value) -> Result<WithdrawnEntry, serde_json::Error> {
        serde_json::from_value(entry)
    }

    #[test]
    fn a_withdrawal_names_versions_or_all_and_says_why() -> Result<(), serde_json::Error> {
        let one = json!({
            "id": "mail", "versions": ["1.0.0", "1.1.0"], "action": "stop",
            "reason": { "en": "It loses mail.", "de": "Sie verliert Nachrichten." },
        });
        let read_one = read(one.clone())?;
        assert!(read_one.stops);
        assert_eq!(read_one.reasons["de"], "Sie verliert Nachrichten.");
        assert_eq!(serde_json::to_value(read_one)?, one);

        let every = read(json!({ "id": "mail", "versions": "all", "action": "warn" }))?;
        assert_eq!((every.versions, every.stops), (None, false));
        Ok(())
    }

    #[test]
    fn a_reason_holds_no_signs_that_nobody_sees() -> Result<(), serde_json::Error> {
        let written = "It \u{202e}loses\u{2066}\u{200f} mail.\u{0}\u{200b}";
        let entry = read(json!({
            "id": "mail", "versions": "all", "action": "stop",
            "reason": { "en": written, "de": "\u{202e}\u{2069}" },
        }))?;
        assert_eq!(entry.reasons["en"], "It loses mail.");
        assert!(!entry.reasons.contains_key("de"));
        Ok(())
    }

    #[test]
    fn an_action_of_a_later_format_warns() -> Result<(), serde_json::Error> {
        let later = read(json!({ "id": "mail", "versions": "all", "action": "quarantine" }))?;
        assert!(!later.stops);
        Ok(())
    }

    #[test]
    fn a_withdrawal_that_cannot_be_understood_is_an_error() {
        for wrong in [
            json!({ "id": "mail", "action": "stop" }),
            json!({ "id": "mail", "versions": [], "action": "stop" }),
            json!({ "id": "mail", "versions": [""], "action": "stop" }),
            json!({ "id": "mail", "versions": "every", "action": "stop" }),
            json!({ "id": "mail", "versions": "all" }),
            json!({ "versions": "all", "action": "stop" }),
            json!("mail"),
        ] {
            assert!(read(wrong.clone()).is_err(), "{wrong}");
        }
    }
}
