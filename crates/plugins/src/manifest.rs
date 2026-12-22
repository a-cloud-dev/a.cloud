use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{PluginError, Result};
use crate::manifest_sections::{
    ChangelogSection, EventSection, JobSection, PeersSection, ScreenshotSection,
    SubscriptionSection,
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkSection {
    #[serde(default = "default_zone")]
    pub default_min_zone: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default = "default_worker_pool")]
    pub worker_pool: String,
    #[serde(default)]
    pub allow_cross_zone_write_only: bool,
}

fn default_zone() -> String {
    "vpn".to_owned()
}

fn default_worker_pool() -> String {
    "zone".to_owned()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilitiesSection {
    #[serde(default)]
    pub http: Vec<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigFieldSpec {
    #[serde(rename = "type", default = "default_field_type")]
    pub field_type: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
}

fn default_field_type() -> String {
    "text".to_owned()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigSection {
    #[serde(default)]
    pub instance: BTreeMap<String, ConfigFieldSpec>,
    #[serde(default)]
    pub project: BTreeMap<String, ConfigFieldSpec>,
    #[serde(default)]
    pub folder: BTreeMap<String, ConfigFieldSpec>,
    #[serde(default)]
    pub user: BTreeMap<String, ConfigFieldSpec>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotContribution {
    #[serde(default)]
    pub id: String,
    pub target: String,
    #[serde(default = "default_slot_mode")]
    pub mode: String,
    #[serde(default)]
    pub entry: String,
    #[serde(default)]
    pub title: String,
}

fn default_slot_mode() -> String {
    "declarative".to_owned()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditorContribution {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub mime_types: Vec<String>,
    #[serde(default = "default_editor_mode")]
    pub mode: String,
    #[serde(default)]
    pub entry: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

fn default_editor_mode() -> String {
    "canvas".to_owned()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolContribution {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub write: bool,
    #[serde(default = "default_tool_params")]
    pub parameters: Value,
}

fn default_tool_params() -> Value {
    serde_json::json!({"type": "object", "properties": {}})
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContributesSection {
    #[serde(default)]
    pub smart_links: Vec<String>,
    #[serde(default)]
    pub webhooks: Vec<String>,
    #[serde(default)]
    pub automation_triggers: Vec<String>,
    #[serde(default)]
    pub automation_actions: Vec<String>,
    #[serde(default)]
    pub slots: Vec<SlotContribution>,
    #[serde(default)]
    pub editors: Vec<EditorContribution>,
    #[serde(default)]
    pub ai_tools: Vec<ToolContribution>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub component_actions: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatabaseSection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compatible_from: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceSection {
    pub kind: String,
    pub actions: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roles: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_min_acloud")]
    pub min_acloud: String,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_runtime")]
    pub runtime: String,
    #[serde(default = "default_entry")]
    pub entry: String,
    #[serde(default)]
    pub http_endpoint: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub screenshots: Vec<ScreenshotSection>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub summaries: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub descriptions: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changelog: Vec<ChangelogSection>,
    #[serde(default)]
    pub video: Option<String>,
    #[serde(default)]
    pub readme: Option<String>,
    #[serde(default)]
    pub network: NetworkSection,
    #[serde(default)]
    pub capabilities: CapabilitiesSection,
    #[serde(default)]
    pub config: ConfigSection,
    #[serde(default)]
    pub contributes: ContributesSection,
    #[serde(default)]
    pub database: DatabaseSection,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resources: Vec<ResourceSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subscriptions: Vec<SubscriptionSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<EventSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jobs: Vec<JobSection>,
    #[serde(default)]
    pub peers: PeersSection,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub secrets: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub notifications: BTreeMap<String, BTreeMap<String, String>>,
}

fn default_min_acloud() -> String {
    "0.5.0".to_owned()
}

fn default_category() -> String {
    "productivity".to_owned()
}

fn default_runtime() -> String {
    "wasm".to_owned()
}

fn default_entry() -> String {
    "plugin.wasm".to_owned()
}

impl PluginManifest {
    pub fn parse_toml(raw: &str) -> Result<Self> {
        let parsed: Self =
            toml::from_str(raw).map_err(|error| PluginError::InvalidManifest(error.to_string()))?;
        parsed.validate()?;
        Ok(parsed)
    }

    #[cfg(feature = "component-preview")]
    pub(crate) fn parse_component_toml(raw: &str) -> Result<Self> {
        let table = raw
            .parse::<toml::Table>()
            .map_err(|error| PluginError::InvalidManifest(error.to_string()))?;
        if !matches!(table.get("entry"), Some(toml::Value::String(_))) {
            return Err(PluginError::InvalidManifest(
                "component runtime requires an explicit entry".to_owned(),
            ));
        }
        let manifest: Self = toml::Value::Table(table)
            .try_into()
            .map_err(|error: toml::de::Error| PluginError::InvalidManifest(error.to_string()))?;
        manifest.validate_for_runtime(true)?;
        Ok(manifest)
    }

    #[cfg(feature = "component-preview")]
    pub fn component_action_path(&self, action: &str) -> Option<String> {
        let actions = &self.contributes.component_actions;
        (self.runtime == "component"
            && valid_plugin_id(action)
            && valid_component_actions(actions)
            && actions.iter().any(|declared| declared == action))
        .then(|| format!("/actions/{action}"))
    }

    pub fn validate(&self) -> Result<()> {
        self.validate_for_runtime(false)
    }

    fn validate_for_runtime(&self, component_admission: bool) -> Result<()> {
        if !valid_plugin_id(&self.id) {
            return Err(PluginError::InvalidManifest(format!(
                "invalid plugin id `{}`",
                self.id
            )));
        }
        if self.name.trim().is_empty() || self.name.len() > 80 {
            return Err(PluginError::InvalidManifest(
                "plugin name must be 1..=80 characters".to_owned(),
            ));
        }
        if self.version.trim().is_empty() || self.version.len() > 32 {
            return Err(PluginError::InvalidManifest(
                "plugin version must be 1..=32 characters".to_owned(),
            ));
        }
        let runtime_supported = if component_admission {
            self.runtime == "component" && self.http_endpoint.is_none()
        } else {
            matches!(self.runtime.as_str(), "wasm" | "http" | "builtin")
        };
        if !runtime_supported {
            return Err(PluginError::InvalidManifest(format!(
                "unsupported runtime `{}`",
                self.runtime
            )));
        }
        if self.runtime == "http" && self.http_endpoint.as_deref().unwrap_or("").is_empty() {
            return Err(PluginError::InvalidManifest(
                "http runtime requires http_endpoint".to_owned(),
            ));
        }
        let actions = &self.contributes.component_actions;
        if (!component_admission && !actions.is_empty()) || !valid_component_actions(actions) {
            return Err(PluginError::InvalidManifest(
                "component actions must be unique valid IDs on a component manifest (at most 64)"
                    .to_owned(),
            ));
        }
        Ok(())
    }
}

pub fn valid_plugin_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}

fn valid_component_actions(actions: &[String]) -> bool {
    let mut names = std::collections::BTreeSet::new();
    actions.len() <= 64
        && actions
            .iter()
            .all(|name| valid_plugin_id(name) && names.insert(name))
}

#[cfg(all(test, feature = "component-preview"))]
mod action_tests {
    use super::PluginManifest;

    fn manifest(actions: &str) -> String {
        format!(
            "id = 'forms'\nname = 'Forms'\nversion = '2.0.0'\nruntime = 'component'\nentry = 'component.wasm'\n[contributes]\ncomponent_actions = {actions}\n"
        )
    }

    #[test]
    fn only_a_declared_action_resolves_to_fixed_ingress() -> Result<(), Box<dyn std::error::Error>>
    {
        let declared =
            PluginManifest::parse_component_toml(&manifest("['refresh', 'submit-form']"))?;
        let snapshot = serde_json::from_value::<PluginManifest>(serde_json::to_value(declared)?)?;
        assert_eq!(
            snapshot.component_action_path("submit-form").as_deref(),
            Some("/actions/submit-form")
        );
        for action in [
            "missing",
            "../submit-form",
            "/submit-form",
            "submit-form?x=y",
            "SUBMIT-FORM",
        ] {
            assert_eq!(snapshot.component_action_path(action), None);
        }
        Ok(())
    }

    #[test]
    fn invalid_component_action_declarations_are_rejected() {
        for actions in [
            "['refresh', 'refresh']",
            "['../refresh']",
            "['']",
            "['refresh?x=y']",
        ] {
            assert!(PluginManifest::parse_component_toml(&manifest(actions)).is_err());
        }
        let over_limit = (0..65)
            .map(|id| format!("'action-{id}'"))
            .collect::<Vec<_>>()
            .join(", ");
        assert!(
            PluginManifest::parse_component_toml(&manifest(&format!("[{over_limit}]"))).is_err()
        );
        assert!(
            PluginManifest::parse_toml(
                &manifest("['refresh']").replace("runtime = 'component'", "runtime = 'wasm'")
            )
            .is_err()
        );
    }
}
