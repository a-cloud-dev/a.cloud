use std::collections::BTreeSet;

use serde_json::Value;
use sqlx::PgConnection;

use super::artifacts::ComponentStaging;
use super::door::Entered;
use super::error::ComponentError;

const OFFERED_WITHOUT_A_GRANT: [&str; 6] =
    ["begins", "creates", "dav", "opens", "provides", "serves"];
const INSTALLED: &str = "SELECT manifest_json FROM plugins WHERE id = $1";

pub(super) async fn require_known_reach(
    c: &mut PgConnection,
    staging: &ComponentStaging<'_>,
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    if entered.allows_new() {
        return Ok(());
    }
    let before: Option<Value> = sqlx::query_scalar(INSTALLED)
        .bind(staging.artifact.plugin_id)
        .fetch_optional(c)
        .await?;
    let before = before.as_ref().map(reach).unwrap_or_default();
    match reach(staging.manifest).difference(&before).next() {
        Some(new) => entered.require_approval(|| new.clone()),
        None => Ok(()),
    }
}

fn reach(manifest: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for section in OFFERED_WITHOUT_A_GRANT {
        match manifest.get(section) {
            Some(Value::Array(entries)) => {
                let entries = entries.iter().map(|entry| said(section, entry));
                found.extend(entries);
            }
            Some(Value::Null) | None => {}
            Some(whole) => {
                found.insert(said(section, whole));
            }
        }
    }
    found
}

fn said(section: &str, entry: &Value) -> String {
    format!("{section} {}", without_texts(entry))
}

fn without_texts(value: &Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .iter()
            .filter(|(_, field)| !is_text(field))
            .map(|(name, field)| (name.clone(), without_texts(field)))
            .collect(),
        Value::Array(entries) => entries.iter().map(without_texts).collect(),
        other => other.clone(),
    }
}

fn is_text(value: &Value) -> bool {
    let is_language = |name: &String| name.len() == 2;
    value
        .as_object()
        .is_some_and(|texts| !texts.is_empty() && texts.keys().all(is_language))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::reach;

    #[test]
    fn other_words_widen_nothing_and_another_file_kind_does() {
        let before = json!({"opens": [{"types": ["text/plain"], "name": {"en": "Read"}}]});
        let renamed = json!({"opens": [{"types": ["text/plain"], "name": {"en": "Look"}}]});
        let wider = json!({"opens": [{"types": ["text/plain", "text/csv"]}]});

        assert_eq!(reach(&before), reach(&renamed));
        assert_eq!(reach(&wider).difference(&reach(&before)).count(), 1);
        assert!(reach(&json!({"opens": [], "dav": null})).is_empty());
    }
}
