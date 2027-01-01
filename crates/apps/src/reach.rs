use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use sqlx::PgConnection;

use super::DEFAULT_COMPONENT_SCOPE;
use super::artifacts::ComponentStaging;
use super::door::Entered;
use super::error::ComponentError;
use super::widens::{alone, says};

const TEXTS: [&str; 5] = ["about", "name", "names", "text", "title"];
const CONDITIONS: &str = "needs";
const OF_A_TOOL: [&str; 2] = ["input", "schema"];

const LAST_ACTIVE: &str = "SELECT DISTINCT ON (m.plugin_id) m.plugin_id, m.digest, a.manifest_json
    FROM plugin_component_members m
    JOIN plugin_component_artifacts a ON (a.plugin_id, a.digest) = (m.plugin_id, m.digest)
    WHERE m.scope = $1 AND m.plugin_id = ANY ($2) ORDER BY m.plugin_id, m.generation DESC";
const RELEASES: &str = "SELECT plugin_id, digest, manifest_json FROM plugin_component_artifacts
    WHERE (plugin_id, digest) IN (SELECT * FROM unnest($1::text[], $2::text[]))
    ORDER BY plugin_id";

#[derive(Clone, Debug, sqlx::FromRow)]
pub(super) struct Release {
    pub(super) plugin_id: String,
    pub(super) digest: String,
    manifest_json: Value,
}

pub(super) async fn last_active(
    c: &mut PgConnection,
    scope: &str,
    apps: &[&str],
) -> acloud_base::Result<BTreeMap<String, Release>> {
    let rows: Vec<Release> = sqlx::query_as(LAST_ACTIVE)
        .bind(scope)
        .bind(apps)
        .fetch_all(c)
        .await?;
    let named = rows.into_iter().map(|row| (row.plugin_id.clone(), row));
    Ok(named.collect())
}

pub(super) async fn releases_of(
    c: &mut PgConnection,
    (apps, digests): (&[&str], &[&str]),
) -> acloud_base::Result<Vec<Release>> {
    Ok(sqlx::query_as(RELEASES)
        .bind(apps)
        .bind(digests)
        .fetch_all(c)
        .await?)
}

pub(super) async fn require_known_reach(
    c: &mut PgConnection,
    staging: &ComponentStaging<'_>,
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    if entered.allows_new() {
        return Ok(());
    }
    let app = staging.artifact.plugin_id;
    let active = last_active(c, DEFAULT_COMPONENT_SCOPE, &[app]).await?;
    require_no_wider(staging.manifest, active.get(app), entered)
}

pub(super) fn require_no_wider_release(
    release: &Release,
    active: Option<&Release>,
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    require_no_wider(&release.manifest_json, active, entered)
}

fn require_no_wider(
    manifest: &Value,
    active: Option<&Release>,
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let before = active.map(|release| reach(&release.manifest_json));
    let before = before.unwrap_or_default();
    match reach(manifest).difference(&before).next() {
        Some(new) => entered.require_approval(|| new.clone()),
        None => Ok(()),
    }
}

pub fn more_by_itself(
    before: Option<&Value>,
    now: &Value,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    let wider = alone().filter(move |section| {
        let known = before.map(|before| reach_in(section, before));
        !reach_in(section, now).is_subset(&known.unwrap_or_default())
    });
    wider.map(|section| (section, says(section)))
}

fn reach(manifest: &Value) -> BTreeSet<String> {
    alone()
        .flat_map(|section| reach_in(section, manifest))
        .collect()
}

fn reach_in(section: &str, manifest: &Value) -> BTreeSet<String> {
    match manifest.get(section) {
        Some(Value::Array(tools)) if section == "tools" => tools.iter().flat_map(uses_of).collect(),
        Some(Value::Array(entries)) => entries
            .iter()
            .flat_map(|entry| said(section, entry))
            .collect(),
        Some(Value::Object(parts)) => parts
            .iter()
            .flat_map(|(name, part)| named(&format!("{section} {name}"), part))
            .collect(),
        _ => BTreeSet::new(),
    }
}

fn named(place: &str, part: &Value) -> Vec<String> {
    match part {
        Value::Array(entries) => entries
            .iter()
            .flat_map(|entry| said(place, entry))
            .collect(),
        whole => said(place, whole),
    }
}

fn uses_of(tool: &Value) -> Vec<String> {
    let mut fields: Map<String, Value> = tool.as_object().cloned().unwrap_or_default();
    fields.retain(|field, _| !OF_A_TOOL.contains(&field.as_str()));
    let mut uses = said("tools", &Value::Object(fields.clone()));
    fields.insert("access".to_owned(), Value::from("read"));
    uses.extend(said("tools", &Value::Object(fields)));
    uses
}

fn said(place: &str, entry: &Value) -> Vec<String> {
    let mut entry = without_texts(entry);
    entry.sort_all_objects();
    let Value::Object(fields) = entry else {
        return vec![format!("{place} {entry}")];
    };
    let (lists, whole): (Map<_, _>, Map<_, _>) = fields
        .into_iter()
        .partition(|(name, field)| field.is_array() && name != CONDITIONS);
    let whole = format!("{place} {}", Value::Object(whole));
    let single = lists.iter().flat_map(|(name, list)| {
        let entries = list.as_array().into_iter().flatten();
        let whole = &whole;
        entries.map(move |entry| format!("{whole} {name} {entry}"))
    });
    let mut all: Vec<String> = single.collect();
    all.push(whole);
    all
}

fn without_texts(value: &Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .iter()
            .filter(|(name, field)| !is_text(name, field))
            .map(|(name, field)| (name.clone(), without_texts(field)))
            .collect(),
        Value::Array(entries) => entries.iter().map(without_texts).collect(),
        other => other.clone(),
    }
}

fn is_text(name: &str, value: &Value) -> bool {
    let is_words = |words: &Map<String, Value>| words.values().all(Value::is_string);
    TEXTS.contains(&name) && value.as_object().is_some_and(is_words)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::reach;

    fn is_wider(before: &Value, after: &Value) -> bool {
        reach(after).difference(&reach(before)).next().is_some()
    }

    #[test]
    fn other_words_widen_nothing_and_another_file_kind_does() {
        let before = json!({"opens": [{"types": ["text/plain"], "name": {"en": "Read"}}]});
        let renamed = json!({"opens": [{"types": ["text/plain"], "name": {"en": "Look"}}]});
        let wider = json!({"opens": [{"types": ["text/plain", "text/csv"]}]});
        let needs = |all: Value| json!({"begins": [{"what": "note", "needs": all}]});

        assert!(!is_wider(&before, &renamed));
        assert!(is_wider(&before, &wider));
        assert!(!is_wider(&wider, &before));
        assert!(is_wider(&needs(json!(["to"])), &needs(json!([]))));
        assert!(reach(&json!({"opens": [], "dav": null, "peers": {"optional": []}})).is_empty());
    }

    #[test]
    fn names_that_look_like_texts_hide_nothing() {
        let hook = |scheme: &str| {
            json!({"webhooks": {"title": {
                "title": {"en": "Pushes"}, "signature": {"scheme": scheme, "header": "x"}
            }}})
        };
        let takes = |what: &str| json!({"begins": [{"takes": {"to": what}}]});

        assert!(is_wider(&hook("hmac-sha256"), &hook("token")));
        assert!(is_wider(&takes("line"), &takes("files")));
    }

    #[test]
    fn a_tool_widens_when_it_is_new_or_begins_to_write() {
        let tool = |access: &str, input: &str| json!({"tools": [{"name": "find", "access": access, "input": input}]});

        assert!(is_wider(&json!({}), &tool("read", "a")));
        assert!(is_wider(&tool("read", "a"), &tool("write", "a")));
        assert!(!is_wider(&tool("write", "a"), &tool("read", "a")));
        assert!(!is_wider(&tool("read", "a"), &tool("read", "b")));
    }
}
