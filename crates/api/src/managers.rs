use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub enum ManagerAbility {
    #[serde(rename = "apps:read")]
    ReadApps,
    #[serde(rename = "apps:write")]
    WriteApps,
    #[serde(rename = "apps:approve")]
    ApproveApps,
    #[serde(rename = "sources:write")]
    WriteSources,
    #[serde(rename = "pools:write")]
    WritePools,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum ManagerKeyState {
    Valid,
    Expired,
    Revoked,
    MakerLeft,
    Restored,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ManagerKeyView {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub abilities: Vec<ManagerAbility>,
    pub networks: Vec<String>,
    pub apps: Vec<String>,
    pub takes_over: bool,
    pub made_by: String,
    #[ts(type = "number")]
    pub made_at: i64,
    #[ts(type = "number")]
    pub expires_at: i64,
    #[ts(type = "number | null")]
    pub last_used_at: Option<i64>,
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    pub state: ManagerKeyState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ManagedThing {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ManagerView {
    pub id: String,
    pub keys: Vec<ManagerKeyView>,
    pub apps: Vec<ManagedThing>,
    pub sources: Vec<ManagedThing>,
    pub pools: Vec<ManagedThing>,
    pub running: Vec<RunningSet>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct RunningSet {
    pub set: String,
    #[ts(type = "number")]
    pub since: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateManagerKeyRequest {
    pub manager: String,
    pub name: String,
    pub abilities: Vec<ManagerAbility>,
    pub networks: Vec<String>,
    pub apps: Vec<String>,
    pub takes_over: bool,
    #[ts(type = "number")]
    pub days: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreatedManagerKey {
    #[ts(type = "number")]
    pub id: i64,
    pub secret: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct EmergencyReasonRequest {
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WithdrawnThing {
    App,
    Permission {
        capability: String,
        resource: Option<String>,
    },
    Connection {
        consumer_digest: String,
        interface: String,
        provider: String,
        provider_digest: String,
    },
    Event {
        consumer_digest: String,
        source: String,
        name: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct EmergencyRequest {
    pub reason: String,
    pub withdraw: WithdrawnThing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ManagementStopView {
    pub by: Option<String>,
    #[ts(type = "number")]
    pub at: i64,
    pub what: String,
    pub is_whole_app: bool,
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ManagementView {
    pub manager: String,
    pub set: String,
    #[ts(type = "number")]
    pub since: i64,
    #[ts(type = "number | null")]
    pub last_seen_at: Option<i64>,
    pub has_key: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AppManagementView {
    pub managed: Option<ManagementView>,
    pub stop: Option<ManagementStopView>,
    pub ended: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum ManagementRefusalCode {
    Managed,
    InSet,
    NotTaken,
    NeedsTakeover,
    NeedsAllowance,
    Distrusted,
    NeedsApproval,
    Stopped,
    Withdrawn,
    OtherAuthor,
    FormerAuthor,
    LeftByOtherAuthor,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AllowManagementRequest {
    pub manager: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ManageKeyView {
    pub manager: String,
    pub key: String,
    pub abilities: Vec<ManagerAbility>,
    pub apps: Vec<String>,
    #[ts(type = "number")]
    pub expires_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StopLeftBehind {
    pub app: String,
    pub name: String,
    pub stop: ManagementStopView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum ManagedKind {
    App,
    Source,
    Pool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct EndedManagement {
    pub id: String,
    pub name: String,
    pub kind: ManagedKind,
    pub manager: String,
    #[ts(type = "number")]
    pub at: i64,
}
