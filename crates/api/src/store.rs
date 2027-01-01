use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AppAuthorQuestionView, ComponentEdgeView};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "lowercase")]
pub enum StoreSection {
    #[default]
    Discover,
    Installed,
    Updates,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "lowercase")]
pub enum StoreAppState {
    Available,
    Installed,
    Update,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StorePictureView {
    pub url: String,
    pub alt: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StoreCardView {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub category: String,
    pub version: String,
    pub icon_url: Option<String>,
    pub screenshot: Option<StorePictureView>,
    pub state: StoreAppState,
    pub is_off: bool,
    pub open_url: Option<String>,
    pub needs: Vec<String>,
    pub needs_update: bool,
    pub cannot_start: bool,
    pub needs_cloud: Option<String>,
    pub must_choose_source: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StoreSourceView {
    pub registry_id: String,
    pub name: String,
    pub url: String,
    pub publisher: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StorePageView {
    pub section: StoreSection,
    pub category: Option<String>,
    pub query: String,
    pub categories: Vec<String>,
    pub highlight: Option<StoreCardView>,
    pub apps: Vec<StoreCardView>,
    pub updates: u32,
    pub unreachable: Vec<String>,
    pub removed: Vec<AdminRemovedAppView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminRemovedAppView {
    pub id: String,
    pub name: String,
    #[ts(type = "number")]
    pub removed_at: i64,
    #[ts(type = "number")]
    pub size: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StoreReleaseView {
    pub version: String,
    pub date: String,
    pub entries: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StorePermission {
    pub capability: String,
    pub resource: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StoreConnectionView {
    pub name: String,
    pub title: String,
    pub hint: String,
    pub is_changing: bool,
    pub is_personal: bool,
    pub edge: ComponentEdgeView,
    pub is_new: bool,
    pub is_turned_off: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StoreChoiceView {
    pub interface: String,
    pub required: bool,
    pub candidates: Vec<StoreConnectionView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoreChoice {
    pub interface: String,
    pub provider: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoreSubscription {
    pub consumer: String,
    pub consumer_digest: String,
    pub source: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StoreSubscriptionView {
    pub subscription: StoreSubscription,
    pub title: String,
    pub hint: String,
    pub is_new: bool,
    pub is_available: bool,
    pub is_turned_off: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StorePermissionView {
    pub permission: StorePermission,
    pub title: String,
    pub hint: String,
    pub is_new: bool,
    pub is_turned_off: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StoreOfferView {
    pub registry_id: String,
    pub sha256: String,
    #[ts(type = "number")]
    pub revision: i64,
    pub permissions: Vec<StorePermissionView>,
    pub connections: Vec<StoreConnectionView>,
    pub choices: Vec<StoreChoiceView>,
    pub subscriptions: Vec<StoreSubscriptionView>,
    pub is_asking_for_more: bool,
    pub is_sending_personal_data: bool,
    pub is_newly_taking_copies: bool,
    pub turns_on: bool,
    pub blocked: Option<String>,
    pub refused: Option<BTreeMap<String, String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StoreAppView {
    pub card: StoreCardView,
    pub description: String,
    pub publisher: String,
    pub screenshots: Vec<StorePictureView>,
    pub video_url: Option<String>,
    pub releases: Vec<StoreReleaseView>,
    pub permissions: Vec<StorePermissionView>,
    pub languages: Vec<String>,
    pub licences_url: Option<String>,
    pub categories: Vec<String>,
    pub updates: u32,
    pub offer: Option<StoreOfferView>,
    pub source: Option<String>,
    pub sources: Vec<StoreSourceView>,
    pub author_question: Option<AppAuthorQuestionView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstallAppRequest {
    pub registry_id: String,
    pub sha256: String,
    #[ts(type = "number")]
    pub expected_revision: i64,
    pub permissions: Vec<StorePermission>,
    pub connections: Vec<ComponentEdgeView>,
    #[serde(default)]
    pub choices: Vec<StoreChoice>,
    pub subscriptions: Vec<StoreSubscription>,
    #[serde(default)]
    pub turn_on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppVersionRequest {
    pub digest: String,
    #[ts(type = "number")]
    pub expected_revision: i64,
    pub permissions: Vec<StorePermission>,
    pub connections: Vec<ComponentEdgeView>,
    #[serde(default)]
    pub turn_on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoreRefusal {
    pub kind: StoreRefusalKind,
    pub subject: String,
    pub object: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum StoreRefusalKind {
    Permission,
    Connection,
    Event,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StoreTurnedOff {
    pub refusal: StoreRefusal,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StoreOutdatedRefusal {
    pub needs_update: String,
    pub generation: String,
}
