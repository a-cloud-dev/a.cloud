use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ResourceAccess {
    #[default]
    Available,
    #[serde(rename_all = "camelCase")]
    ZoneRestricted {
        required_zone: String,
        zone_label: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ZoneSummary {
    pub id: String,
    pub label: String,
    pub rank: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum TargetAccessState {
    Allowed,
    Locked,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct TargetAccessView {
    pub state: TargetAccessState,
    pub required_zone: Option<String>,
    pub zone_label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AccessContextView {
    pub zone: ZoneSummary,
    pub apps: BTreeMap<String, TargetAccessView>,
    pub plugins: BTreeMap<String, TargetAccessView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct NetworkZoneView {
    pub id: String,
    pub label: String,
    pub rank: i32,
    pub cidrs: Vec<String>,
    pub proxy_header_value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ExposurePolicyView {
    pub target_kind: String,
    pub target_id: String,
    pub min_zone_id: String,
    pub outside_ui: String,
    pub mask_metadata: bool,
    pub allow_cross_zone_write_only: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct NetworkAdminView {
    pub current_zone: ZoneSummary,
    pub bound_by_container: bool,
    pub zones: Vec<NetworkZoneView>,
    pub policies: Vec<ExposurePolicyView>,
    pub refused: Vec<String>,
    pub roles: Vec<String>,
    pub blob_backend: String,
    pub event_bus: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdateZonesRequest {
    pub zones: Vec<NetworkZoneView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdatePoliciesRequest {
    pub policies: Vec<ExposurePolicyView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdateRefusedNetworksRequest {
    pub refused: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ZoneRestrictedError {
    pub code: String,
    pub target: String,
    pub required_zone: String,
    pub zone_label: String,
}

pub fn export_access_types(config: &Config) -> Result<(), ExportError> {
    ResourceAccess::export_all(config)?;
    ZoneSummary::export_all(config)?;
    TargetAccessState::export_all(config)?;
    TargetAccessView::export_all(config)?;
    AccessContextView::export_all(config)?;
    NetworkZoneView::export_all(config)?;
    ExposurePolicyView::export_all(config)?;
    NetworkAdminView::export_all(config)?;
    UpdateZonesRequest::export_all(config)?;
    UpdatePoliciesRequest::export_all(config)?;
    UpdateRefusedNetworksRequest::export_all(config)?;
    ZoneRestrictedError::export_all(config)?;

    Ok(())
}
