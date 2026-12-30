use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum ReadingStateView {
    NotAsked,
    Refused,
    Given,
    SwitchedOff,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ReadingView {
    pub state: ReadingStateView,
    pub kinds: Vec<String>,
    pub asks: Vec<String>,
    pub with_shared: bool,
    pub why: Option<String>,
    pub in_agent_keys: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ReadingRequest {
    pub allow: bool,
    pub kinds: Vec<String>,
    pub with_shared: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ReadingAnswer {
    #[ts(type = "number")]
    pub left_agents: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct GivenReadingView {
    pub plugin: String,
    pub kinds: Vec<String>,
    pub with_shared: bool,
    #[ts(type = "number")]
    pub given_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminReadingView {
    pub kinds: Vec<String>,
    pub is_allowed: bool,
    #[ts(type = "number")]
    pub people: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminReadingRequest {
    pub allowed: bool,
}
