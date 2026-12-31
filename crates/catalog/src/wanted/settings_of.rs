use std::collections::BTreeMap;

use acloud_api::{PlannedChange, PlannedMark, PlannedPart};
use acloud_apps::settings::{MAX_SETTING_TEXT, SettingChange, SettingValue};
use acloud_plugins::PluginManifest;
use acloud_plugins::manifest::ConfigFieldSpec;
use serde_json::Value;

use super::offers::default_of;
use crate::settings::checked_setting;

const SECRET: &str = "secret";

pub type Entered = BTreeMap<String, Value>;

pub fn wanted_settings(
    manifest: &PluginManifest,
    wanted: &Entered,
) -> Result<BTreeMap<String, SettingValue>, Vec<String>> {
    let (mut kept, mut wrong) = (BTreeMap::new(), Vec::new());
    for (name, value) in wanted {
        match one(manifest, name, value) {
            Ok(Some(value)) => {
                kept.insert(name.clone(), value);
            }
            Ok(None) => {}
            Err(sentence) => wrong.push(sentence),
        }
    }
    let missing = offered(manifest).filter(|(name, _)| !wanted.contains_key(*name));
    let missing = missing.filter(|(name, _)| checked_setting(manifest, name, None).is_err());
    wrong.extend(missing.map(|(name, _)| needed(manifest, name)));
    if wrong.is_empty() {
        Ok(kept)
    } else {
        Err(wrong)
    }
}

fn one(
    manifest: &PluginManifest,
    name: &str,
    value: &Value,
) -> Result<Option<SettingValue>, String> {
    let app = &manifest.name;
    let Some(spec) = manifest.config.instance.get(name) else {
        return Err(format!(
            "{app} {} has no setting {name}. {}",
            manifest.version,
            allowed(manifest)
        ));
    };
    if spec.field_type == SECRET {
        return Err(format!(
            "{name} of {app} is a secret. Name it under secrets."
        ));
    }
    let is_number_in_quotes = spec.field_type == "integer" && !value.is_i64();
    let found = if is_number_in_quotes {
        Err("number")
    } else {
        checked_setting(manifest, name, Some(value))
    };
    found.map_err(|reason| match reason {
        "required" => needed(manifest, name),
        "long" => format!("{name} of {app} is longer than {MAX_SETTING_TEXT} bytes."),
        _ => format!("{name} of {app} must be {}.", kind(spec)),
    })
}

fn needed(manifest: &PluginManifest, name: &str) -> String {
    let kind = manifest.config.instance.get(name).map(kind);
    format!(
        "{} {} needs the setting {name}: {}.",
        manifest.name,
        manifest.version,
        kind.unwrap_or_default()
    )
}

fn offered(manifest: &PluginManifest) -> impl Iterator<Item = (&String, &ConfigFieldSpec)> {
    let all = manifest.config.instance.iter();
    all.filter(|(_, spec)| spec.field_type != SECRET)
}

fn allowed(manifest: &PluginManifest) -> String {
    let names: Vec<&str> = offered(manifest).map(|(name, _)| name.as_str()).collect();
    if names.is_empty() {
        return "It has no settings.".to_owned();
    }
    format!("It has: {}.", names.join(", "))
}

pub(super) fn kind(spec: &ConfigFieldSpec) -> String {
    if !spec.choices.is_empty() {
        let values: Vec<&str> = spec.choices.iter().map(|one| one.value.as_str()).collect();
        return format!("one of {}", values.join(", "));
    }
    match spec.field_type.as_str() {
        "integer" => "a whole number",
        "boolean" => "true or false",
        _ => "a text",
    }
    .to_owned()
}

fn setting(mark: PlannedMark, name: &str, says: String) -> PlannedChange {
    PlannedChange::new((mark, PlannedPart::Setting), name, says)
}

fn unset(spec: &ConfigFieldSpec) -> String {
    match default_of(&spec.field_type, spec.default.as_deref()) {
        Value::Null => "not set".to_owned(),
        default => format!("{default} (default)"),
    }
}

pub(super) fn changes(
    manifest: &PluginManifest,
    entered: Option<&Entered>,
    kept: &BTreeMap<String, SettingValue>,
) -> (Vec<SettingChange>, Vec<PlannedChange>) {
    let (mut changes, mut said) = (Vec::new(), Vec::new());
    for (name, spec) in offered(manifest) {
        let before = entered.and_then(|entered| entered.get(name));
        let after = kept.get(name);
        if before == after.map(SettingValue::json).as_ref() {
            continue;
        }
        said.push(match (before, after) {
            (Some(before), Some(after)) => {
                let says = format!("setting {name}: {before} -> {}", after.json());
                setting(PlannedMark::Change, name, says)
            }
            (_, Some(after)) => {
                let says = format!("setting {name}: {} -> {}", unset(spec), after.json());
                setting(PlannedMark::Add, name, says)
            }
            (before, None) => {
                let before = before.map(Value::to_string).unwrap_or_default();
                let says = format!("setting {name}: {before} -> {}", unset(spec));
                setting(PlannedMark::Remove, name, says)
            }
        });
        changes.push((name.clone(), after.cloned()));
    }
    (changes, said)
}

pub fn changed_settings(before: &PluginManifest, now: &PluginManifest) -> Vec<String> {
    let version = &now.version;
    let had = |name: &str| offered(before).any(|(one, _)| one == name);
    let has = |name: &str| offered(now).any(|(one, _)| one == name);
    let former = |spec: &ConfigFieldSpec| {
        let name = spec.formerly.clone();
        name.filter(|name| had(name) && !has(name))
    };
    let renamed: BTreeMap<String, &str> = offered(now)
        .filter(|(name, _)| !had(name))
        .filter_map(|(name, spec)| Some((former(spec)?, name.as_str())))
        .collect();
    let gone = offered(before).filter(|(name, _)| !has(name));
    let gone = gone.map(|(name, _)| match renamed.get(name) {
        Some(new) => format!("{name} is called {new} from {version} on."),
        None => format!("{name} is gone in {version}."),
    });
    let was_needed = |name: &str| checked_setting(before, name, None) == Err("required");
    let needed = offered(now).filter(|(name, _)| {
        checked_setting(now, name, None) == Err("required") && !was_needed(name)
    });
    let needed = needed.map(|(name, _)| format!("{name} is required from {version} on."));
    gone.chain(needed).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn chat(version: &str, instance: Value) -> PluginManifest {
        serde_json::from_value(json!({
            "id": "chat", "name": "Chat", "version": version,
            "runtime": "component", "entry": "component.wasm",
            "config": { "instance": instance }
        }))
        .expect("a manifest")
    }

    fn today() -> PluginManifest {
        chat(
            "0.4.0",
            json!({
                "days": { "type": "integer", "default": "7" },
                "moon": { "type": "boolean" },
                "place": { "type": "text", "required": true },
                "token": { "type": "secret", "required": true },
                "unit": { "type": "text", "choices": [
                    { "value": "metre", "name": {} }, { "value": "foot", "name": {} }
                ] }
            }),
        )
    }

    fn wrong(wanted: Value) -> Vec<String> {
        let wanted = serde_json::from_value(wanted).expect("settings");
        wanted_settings(&today(), &wanted).expect_err("something is wrong")
    }

    #[test]
    fn what_the_package_offers_is_taken() {
        let wanted = json!({"days": 30, "moon": true, "place": "Kiel", "unit": "foot"});
        let wanted = serde_json::from_value(wanted).expect("settings");

        let kept = wanted_settings(&today(), &wanted).expect("all right");

        assert_eq!(kept["days"], SettingValue::Integer(30));
        assert_eq!(kept.len(), 4);
    }

    #[test]
    fn an_unknown_name_is_refused_with_the_names_there_are() {
        assert_eq!(
            wrong(json!({"place": "Kiel", "retention": 3})),
            ["Chat 0.4.0 has no setting retention. It has: days, moon, place, unit."]
        );
    }

    #[test]
    fn a_wrong_kind_says_which_one_it_must_be() {
        let wanted = json!({"days": "30", "moon": "yes", "place": "Kiel", "unit": "mile"});
        assert_eq!(
            wrong(wanted),
            [
                "days of Chat must be a whole number.",
                "moon of Chat must be true or false.",
                "unit of Chat must be one of metre, foot.",
            ]
        );
    }

    #[test]
    fn a_missing_or_empty_required_one_is_named_and_a_secret_is_none() {
        let needed = "Chat 0.4.0 needs the setting place: a text.";
        assert_eq!(wrong(json!({})), [needed]);
        assert_eq!(wrong(json!({"place": " "})), [needed]);
        let secret = wrong(json!({"place": "Kiel", "token": "test-only-9d2f"}));
        assert_eq!(
            secret,
            ["token of Chat is a secret. Name it under secrets."]
        );
    }

    #[test]
    fn a_new_version_says_what_is_gone_renamed_and_newly_needed() {
        let next = chat(
            "0.5.0",
            json!({
                "keep_days": { "type": "integer", "formerly": "days" },
                "place": { "type": "text", "required": true },
                "region": { "type": "text", "required": true },
                "unit": { "type": "text", "formerly": "never" }
            }),
        );
        assert_eq!(
            changed_settings(&today(), &next),
            [
                "days is called keep_days from 0.5.0 on.",
                "moon is gone in 0.5.0.",
                "region is required from 0.5.0 on.",
            ]
        );
        assert!(changed_settings(&today(), &today()).is_empty());
    }
}
