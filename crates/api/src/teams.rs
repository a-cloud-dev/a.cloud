use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::LeavingView;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum TeamRole {
    Viewer,
    Editor,
    Manager,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct TeamGroupView {
    #[ts(type = "number")]
    pub group_id: i64,
    pub name: String,
    pub role: TeamRole,
    pub permissions: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct TeamFolderView {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    #[ts(type = "number")]
    pub node_id: i64,
    #[ts(type = "number | null")]
    pub quota_bytes: Option<i64>,
    #[ts(type = "number")]
    pub used: i64,
    #[ts(type = "number")]
    pub trashed: i64,
    #[ts(type = "number | null")]
    pub deleted_at: Option<i64>,
    pub leaving: Option<LeavingView>,
    pub groups: Vec<TeamGroupView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateTeamFolderRequest {
    pub name: String,
    #[ts(type = "number | null")]
    pub quota_bytes: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdateTeamFolderRequest {
    pub name: String,
    #[ts(type = "number | null")]
    pub quota_bytes: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SetTeamGroupRequest {
    #[ts(type = "number")]
    pub group_id: i64,
    pub role: TeamRole,
}
