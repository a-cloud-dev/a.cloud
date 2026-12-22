use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ComponentArtifactView {
    pub plugin: String,
    pub digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ComponentEdgeView {
    pub consumer: String,
    pub consumer_digest: String,
    pub interface: String,
    pub provider: String,
    pub provider_digest: String,
    pub export: String,
    pub required: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ComponentMigrationView {
    pub plugin: String,
    #[ts(type = "number")]
    pub number: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ComponentSubscriptionView {
    pub consumer: String,
    pub consumer_digest: String,
    pub source: String,
    pub name: String,
    pub approved: bool,
    pub text: Option<String>,
    pub undeclared: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ComponentPlanView {
    #[ts(type = "number")]
    pub revision: i64,
    pub order: Vec<ComponentArtifactView>,
    pub edges: Vec<ComponentEdgeView>,
    pub migrations: Vec<ComponentMigrationView>,
    pub subscriptions: Vec<ComponentSubscriptionView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ComponentGenerationView {
    #[ts(type = "number")]
    pub generation: i64,
    #[ts(type = "number")]
    pub revision: i64,
    #[ts(type = "number | null")]
    pub rollback_of: Option<i64>,
    pub order: Vec<ComponentArtifactView>,
    pub edges: Vec<ComponentEdgeView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ComponentRuntimeView {
    #[ts(type = "number")]
    pub revision: i64,
    pub active: Option<ComponentGenerationView>,
    #[ts(type = "number | null")]
    pub serving: Option<i64>,
    pub failure: Option<String>,
    #[ts(type = "number[]")]
    pub retained: Vec<i64>,
    pub loaded_workloads: u32,
    pub running_calls: u32,
    pub live_stores: u32,
    #[ts(type = "number")]
    pub dropped_audit_records: u64,
}

pub fn export_component_types(config: &Config) -> Result<(), ExportError> {
    ComponentArtifactView::export_all(config)?;
    ComponentEdgeView::export_all(config)?;
    ComponentMigrationView::export_all(config)?;
    ComponentSubscriptionView::export_all(config)?;
    ComponentPlanView::export_all(config)?;
    ComponentGenerationView::export_all(config)?;
    ComponentRuntimeView::export_all(config)
}
