use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamResourceRef {
    pub kind: String,
    #[ts(type = "number")]
    pub id: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamResourceOption {
    pub kind: String,
    #[ts(type = "number")]
    pub id: i64,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamActionView {
    pub id: String,
    pub app: String,
    pub area: String,
    pub summary: String,
    pub grantable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamRoleView {
    pub name: String,
    pub level: i32,
    pub summary: String,
    pub actions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamAppView {
    pub app: String,
    pub label: String,
    pub resource_kinds: Vec<String>,
    pub roles: Vec<IamRoleView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamCatalogueView {
    pub apps: Vec<IamAppView>,
    pub actions: Vec<IamActionView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamPrincipalView {
    pub kind: String,
    #[ts(type = "number")]
    pub id: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamRuleView {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub description: String,
    pub effect: String,
    pub actions: Vec<String>,
    pub principal: Option<IamPrincipalView>,
    pub scope: Option<IamResourceRef>,
    pub condition: String,
    pub condition_role: Option<String>,
    pub enabled: bool,
    pub built_in: bool,
    pub builtin_key: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamRuleRequest {
    pub name: String,
    pub description: Option<String>,
    pub effect: String,
    pub actions: Vec<String>,
    pub principal: Option<IamPrincipalView>,
    pub scope: Option<IamResourceRef>,
    pub condition: String,
    pub condition_role: Option<String>,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamStepView {
    pub source: String,
    pub verdict: String,
    pub detail: String,
    #[ts(type = "number | null")]
    pub rule_id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamDecisionView {
    pub allowed: bool,
    pub hidden: bool,
    pub role: Option<String>,
    pub summary: String,
    pub steps: Vec<IamStepView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamAccessCheckRequest {
    #[ts(type = "number")]
    pub user_id: i64,
    pub action: String,
    pub resource: IamResourceRef,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamAccessCheckView {
    pub user: crate::Person,
    pub resource: IamResourceRef,
    pub resource_label: String,
    pub action: String,
    pub decision: IamDecisionView,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamWhoCanRequest {
    pub action: String,
    pub resource: IamResourceRef,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamWhoCanEntry {
    pub user: crate::Person,
    pub decision: IamDecisionView,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamHoldingView {
    pub resource: IamResourceRef,
    pub label: String,
    pub role: String,
    pub allowed: Vec<String>,
    pub denied: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IamWhatCanView {
    pub user: crate::Person,
    pub holdings: Vec<IamHoldingView>,
}
