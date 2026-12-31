use acloud_api::OfferedSetting;
use acloud_plugins::PluginManifest;
use acloud_plugins::listing::localized;
use serde_json::Value;

use super::settings_of::kind;

const SECRET: &str = "secret";

pub fn offered_settings(manifest: &PluginManifest, language: &str) -> Vec<OfferedSetting> {
    let settings = manifest.config.instance.iter().map(|(name, spec)| {
        let is_secret = spec.field_type == SECRET;
        let title = localized(&spec.name, language, "");
        let hint = localized(&spec.hint, language, "");
        let meaning = [title, hint].into_iter().filter(|text| !text.is_empty());
        OfferedSetting {
            name: name.clone(),
            kind: if is_secret {
                "a secret".to_owned()
            } else {
                kind(spec)
            },
            default: default_of(&spec.field_type, spec.default.as_deref()),
            required: spec.required,
            meaning: meaning.collect::<Vec<_>>().join(". "),
            is_secret,
        }
    });
    let secrets = manifest
        .secrets
        .iter()
        .map(|(name, meaning)| OfferedSetting {
            name: name.clone(),
            kind: "a secret".to_owned(),
            default: Value::Null,
            required: false,
            meaning: meaning.clone(),
            is_secret: true,
        });
    settings.chain(secrets).collect()
}

pub(super) fn default_of(kind: &str, written: Option<&str>) -> Value {
    let Some(written) = written else {
        return Value::Null;
    };
    match kind {
        SECRET => Value::Null,
        "integer" => written.parse::<i64>().map_or(Value::Null, Value::from),
        "boolean" => written.parse::<bool>().map_or(Value::Null, Value::from),
        _ => Value::from(written),
    }
}
