use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AgentFolderOption {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AgentAppOption {
    pub id: String,
    pub name: String,
    pub logo: Option<String>,
    pub can_write: bool,
    pub reads_all: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AgentAppChoice {
    pub id: String,
    pub name: String,
    pub may_write: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AgentAppInput {
    pub id: String,
    pub may_write: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AgentTokenView {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub scopes: Vec<String>,
    pub folders: Vec<AgentFolderOption>,
    pub apps: Vec<AgentAppChoice>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub expires_at: i64,
    #[ts(type = "number | null")]
    pub last_used_at: Option<i64>,
    #[ts(type = "number | null")]
    pub revoked_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AgentCallView {
    #[ts(type = "number")]
    pub id: i64,
    pub agent_name: String,
    pub tool: String,
    pub summary: String,
    pub outcome: String,
    #[ts(type = "number")]
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateAgentTokenRequest {
    pub name: String,
    pub write: bool,
    #[ts(type = "Array<number>")]
    pub folder_ids: Vec<i64>,
    pub apps: Vec<AgentAppInput>,
    #[ts(type = "number")]
    pub days: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreatedAgentToken {
    pub token: AgentTokenView,
    pub secret: String,
}
