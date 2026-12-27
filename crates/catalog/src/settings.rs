use std::collections::BTreeMap;

use acloud_api::{AdminSettingChoiceView, AdminSettingKind, AdminSettingView};
use acloud_apps::settings::{MAX_SETTING_TEXT, SettingValue};
use acloud_plugins::PluginManifest;
use acloud_plugins::listing::localized;
use acloud_plugins::manifest::ConfigFieldSpec;
use serde_json::Value;

use super::catalog::App;

fn kind_of(spec: &ConfigFieldSpec) -> Option<AdminSettingKind> {
    match spec.field_type.as_str() {
        "integer" => Some(AdminSettingKind::Number),
        "boolean" => Some(AdminSettingKind::Switch),
        "text" | "url" | "select" if spec.choices.is_empty() => Some(AdminSettingKind::Text),
        "text" | "url" | "select" => Some(AdminSettingKind::Choice),
        _ => None,
    }
}

fn current(spec: &ConfigFieldSpec, stored: Option<&Value>) -> Option<SettingValue> {
    let default = spec.default.clone().map(Value::from);
    SettingValue::current(&spec.field_type, stored, default.as_ref())
}

fn is_missing(spec: &ConfigFieldSpec, stored: Option<&Value>) -> bool {
    spec.required
        && match current(spec, stored) {
            None => true,
            Some(SettingValue::Text(text)) => text.trim().is_empty(),
            Some(_) => false,
        }
}

fn readable(name: &str) -> String {
    let words = name.replace(['_', '-', '.'], " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn label(name: &str, spec: &ConfigFieldSpec, language: &str) -> String {
    localized(&spec.name, language, &readable(name)).to_owned()
}

impl App {
    pub fn settings(&self, language: &str) -> Vec<AdminSettingView> {
        self.manifest().map_or_else(Vec::new, |manifest| {
            described(&manifest, &self.settings, language)
        })
    }

    pub fn missing_settings(&self, language: &str) -> Vec<String> {
        let Some(manifest) = self.manifest() else {
            return Vec::new();
        };
        manifest
            .config
            .instance
            .iter()
            .filter(|(_, spec)| kind_of(spec).is_some())
            .filter(|(name, spec)| is_missing(spec, self.settings.get(*name)))
            .map(|(name, spec)| label(name, spec, language))
            .collect()
    }
}

fn described(
    manifest: &PluginManifest,
    entered: &BTreeMap<String, Value>,
    language: &str,
) -> Vec<AdminSettingView> {
    let mut views: Vec<AdminSettingView> = manifest
        .config
        .instance
        .iter()
        .filter_map(|(name, spec)| {
            let stored = entered.get(name);
            let said = |texts| Some(localized(texts, language, "").to_owned());
            Some(AdminSettingView {
                kind: kind_of(spec)?,
                name: name.clone(),
                label: label(name, spec, language),
                hint: said(&spec.hint).filter(|text| !text.is_empty()),
                example: said(&spec.example).filter(|text| !text.is_empty()),
                required: spec.required,
                is_missing: is_missing(spec, stored),
                value: current(spec, stored).map_or(Value::Null, |value| value.json()),
                choices: spec
                    .choices
                    .iter()
                    .map(|choice| AdminSettingChoiceView {
                        value: choice.value.clone(),
                        label: localized(&choice.name, language, &choice.value).to_owned(),
                    })
                    .collect(),
            })
        })
        .collect();
    views.sort_by_key(|view| !view.required);
    views
}

pub fn checked_setting(
    manifest: &PluginManifest,
    name: &str,
    given: Option<&Value>,
) -> Result<Option<SettingValue>, &'static str> {
    let spec = manifest.config.instance.get(name).ok_or("unknown")?;
    let kind = kind_of(spec).ok_or("unknown")?;
    let value = given
        .filter(|value| !is_blank(value))
        .map(|value| read(kind, spec, value))
        .transpose()?;
    if value.is_none() && is_missing(spec, None) {
        return Err("required");
    }
    Ok(value)
}

fn is_blank(value: &Value) -> bool {
    value.as_str().is_some_and(|text| text.trim().is_empty())
}

fn read(
    kind: AdminSettingKind,
    spec: &ConfigFieldSpec,
    value: &Value,
) -> Result<SettingValue, &'static str> {
    match kind {
        AdminSettingKind::Number => value
            .as_i64()
            .or_else(|| value.as_str()?.trim().parse().ok())
            .map(SettingValue::Integer)
            .ok_or("number"),
        AdminSettingKind::Switch => value.as_bool().map(SettingValue::Boolean).ok_or("choice"),
        AdminSettingKind::Choice => value
            .as_str()
            .filter(|text| spec.choices.iter().any(|choice| choice.value == *text))
            .map(|text| SettingValue::Text(text.to_owned()))
            .ok_or("choice"),
        AdminSettingKind::Text => {
            let text = value.as_str().ok_or("text")?.trim();
            if text.len() > MAX_SETTING_TEXT {
                return Err("long");
            }
            Ok(SettingValue::Text(text.to_owned()))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use acloud_plugins::PluginManifest;
    use serde_json::json;

    use super::described;

    #[test]
    fn a_secret_an_app_declares_as_a_setting_is_never_listed() -> Result<(), serde_json::Error> {
        let manifest: PluginManifest = serde_json::from_value(json!({
            "id": "harbour", "name": "Harbour", "version": "1.0.0",
            "runtime": "component", "entry": "component.wasm",
            "config": { "instance": {
                "first_day": { "type": "text" },
                "token": { "type": "secret", "required": true }
            }}
        }))?;
        let entered = BTreeMap::from([
            ("first_day".to_owned(), json!("monday")),
            ("token".to_owned(), json!("test-only-9d2f")),
        ]);
        let shown = serde_json::to_string(&described(&manifest, &entered, "en"))?;
        assert!(shown.contains("First day") && shown.contains("monday"));
        assert!(!shown.contains("test-only-9d2f") && !shown.contains("token"));
        Ok(())
    }
}
