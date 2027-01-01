use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct DeletionPlanView {
    #[ts(type = "number")]
    pub files: i64,
    #[ts(type = "number")]
    pub folders: i64,
    #[ts(type = "number")]
    pub bytes: i64,
    #[ts(type = "number")]
    pub trashed_bytes: i64,
    #[ts(type = "number")]
    pub version_bytes: i64,
    #[ts(type = "number")]
    pub links: i64,
    #[ts(type = "number")]
    pub shared_with_others: i64,
    #[ts(type = "number")]
    pub app_tokens: i64,
    #[ts(type = "number")]
    pub retention_days: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum DeletionMode {
    Keep,
    User,
    Team,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct DeleteUserRequest {
    pub mode: DeletionMode,
    #[ts(type = "number | null")]
    pub target_id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct LeavingView {
    #[ts(type = "number")]
    pub done: i64,
    #[ts(type = "number")]
    pub all: i64,
    pub is_stuck: bool,
    pub has_a_way_out: bool,
    #[ts(type = "number")]
    pub next_at: i64,
    pub receiver: Option<LeavingReceiverView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct LeavingReceiverView {
    pub mode: DeletionMode,
    #[ts(type = "number")]
    pub id: i64,
    pub name: Option<String>,
    pub is_gone: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct DeletedAccountView {
    #[ts(type = "number")]
    pub id: i64,
    pub username: String,
    pub display_name: String,
    #[ts(type = "number")]
    pub deleted_at: i64,
    #[ts(type = "number")]
    pub purge_at: i64,
    #[ts(type = "number")]
    pub files: i64,
    #[ts(type = "number")]
    pub folders: i64,
    #[ts(type = "number")]
    pub bytes: i64,
    pub leaving: Option<LeavingView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum LeftThingState {
    Undecided,
    HandingOver,
    Deleting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum LeftThingDelay {
    NoAnswer,
    AppIsOff,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct LeftThingView {
    pub name: Option<String>,
    #[ts(type = "number | null")]
    pub size: Option<i64>,
    #[ts(type = "number")]
    pub at: i64,
    pub state: LeftThingState,
    pub delay: Option<LeftThingDelay>,
    pub may_be_done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UnmanagedResourceView {
    #[ts(type = "number")]
    pub id: i64,
    pub app: String,
    pub number: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    pub shared_with: Vec<String>,
    pub is_unanswered: bool,
    pub left: Option<LeftThingView>,
    #[ts(type = "number")]
    pub more_of_app: i64,
}
