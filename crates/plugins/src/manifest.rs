use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{PluginError, Result};
use crate::listing::Listing;
use crate::manifest_sections::{
    AppSection, CreatesSection, DavSection, EventSection, JobSection, OpensSection, PeersSection,
    ServeSection, ServerSection, SigningSection, SubscriptionSection, ToolSection, WebhookSection,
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

pub type Texts = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceSpec {
    pub value: String,
    pub name: Texts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigFieldSpec {
    #[serde(rename = "type", default = "default_field_type")]
    pub field_type: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub name: Texts,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hint: Texts,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub example: Texts,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<ChoiceSpec>,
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
pub struct ContributesSection {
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<LiveSection>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum LiveSection {
    Shares { read: String, write: String },
    Word(GuardWord),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GuardWord {
    Guarded,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    pub runtime: String,
    pub entry: String,
    #[serde(flatten)]
    pub listing: Listing,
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
    pub signing: BTreeMap<String, SigningSection>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub servers: BTreeMap<String, ServerSection>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub webhooks: BTreeMap<String, WebhookSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ToolSection>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub notifications: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<OpensSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub creates: Vec<CreatesSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub serves: Vec<ServeSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dav: Option<DavSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<AppSection>,
}

fn default_min_acloud() -> String {
    "0.5.0".to_owned()
}

fn default_category() -> String {
    "productivity".to_owned()
}

impl PluginManifest {
    pub(crate) fn parse_component_toml(raw: &str) -> Result<Self> {
        let table = raw
            .parse::<toml::Table>()
            .map_err(|error| PluginError::InvalidManifest(error.to_string()))?;
        require_component_runtime(table.get("runtime").and_then(toml::Value::as_str))?;
        if !matches!(table.get("entry"), Some(toml::Value::String(_))) {
            return Err(PluginError::InvalidManifest(
                "component runtime requires an explicit entry".to_owned(),
            ));
        }
        require_known_keys(&table)?;
        let manifest: Self = toml::Value::Table(table)
            .try_into()
            .map_err(|error: toml::de::Error| PluginError::InvalidManifest(error.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn component_action_path(&self, action: &str) -> Option<String> {
        let actions = &self.contributes.component_actions;
        (self.runtime == "component"
            && valid_plugin_id(action)
            && valid_component_actions(actions)
            && actions.iter().any(|declared| declared == action))
        .then(|| format!("/actions/{action}"))
    }

    fn validate(&self) -> Result<()> {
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
        self.listing.check()?;
        if let Some(name) = self
            .signing
            .keys()
            .find(|name| self.secrets.contains_key(*name))
        {
            return Err(PluginError::InvalidManifest(format!(
                "`{name}` is in [secrets] and in [signing]: a key is one of the two"
            )));
        }
        if !valid_component_actions(&self.contributes.component_actions) {
            return Err(PluginError::InvalidManifest(
                "component actions must be unique valid IDs (at most 64)".to_owned(),
            ));
        }
        Ok(())
    }
}

const KEYS: [&str; 38] = [
    "apps",
    "dav",
    "serves",
    "author",
    "capabilities",
    "category",
    "changelog",
    "config",
    "contributes",
    "creates",
    "database",
    "description",
    "descriptions",
    "entry",
    "events",
    "icon",
    "id",
    "jobs",
    "min_acloud",
    "name",
    "names",
    "network",
    "notifications",
    "opens",
    "peers",
    "readme",
    "resources",
    "runtime",
    "screenshots",
    "secrets",
    "servers",
    "signing",
    "subscriptions",
    "summaries",
    "tools",
    "version",
    "video",
    "webhooks",
];

fn require_known_keys(table: &toml::Table) -> Result<()> {
    match table.keys().find(|key| !KEYS.contains(&key.as_str())) {
        Some(unknown) => Err(PluginError::InvalidManifest(format!(
            "unknown field `{unknown}`"
        ))),
        None => Ok(()),
    }
}

pub fn require_component_runtime(runtime: Option<&str>) -> Result<()> {
    if runtime == Some("component") {
        return Ok(());
    }
    Err(PluginError::InvalidManifest(format!(
        "this package uses the old plugin format (runtime `{}`), which a.cloud no longer runs; it needs a component version",
        runtime.unwrap_or("wasm")
    )))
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

#[cfg(test)]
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
    }

    #[test]
    fn a_package_in_the_old_format_is_refused_by_name() {
        for runtime in ["wasm", "http", "builtin"] {
            let raw = manifest("[]").replace("'component'", &format!("'{runtime}'"));
            let refused = PluginManifest::parse_component_toml(&raw);
            assert!(
                refused.is_err_and(|error| error.to_string().contains("old plugin format")),
                "{runtime}"
            );
        }
    }
}
