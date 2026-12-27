use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum AiProviderKind {
    Ollama,
    OllamaCloud,
    OpenAi,
    Anthropic,
    Gemini,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum AiConfirmationPolicy {
    WriteOnly,
    Always,
    Never,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiSettingsView {
    pub enabled: bool,
    pub provider: AiProviderKind,
    pub endpoint: String,
    pub model: String,
    pub has_api_key: bool,
    pub confirmation: AiConfirmationPolicy,
    pub disabled_apps: Vec<String>,
    pub allow_external_mcp: bool,
    pub max_steps: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiPublicStatus {
    pub enabled: bool,
    pub provider: AiProviderKind,
    pub model: String,
    pub confirmation: AiConfirmationPolicy,
    pub disabled_apps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiContext {
    pub app: String,
    pub path: String,
    pub title: Option<String>,
    #[ts(type = "number | null")]
    pub file_id: Option<i64>,
    pub file_kind: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiHistoryItem {
    pub role: String,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiChatRequest {
    pub messages: Vec<AiHistoryItem>,
    pub context: AiContext,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AiTold {
    Hits { count: u32, query: String },
    Photos { count: u32 },
    Drawn { title: String },
    Cancelled,
    NotAllowed,
    NotUnderstood,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum AiNotice {
    ConfirmFirst,
    StepsUsedUp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiToolTrace {
    pub id: String,
    pub tool: String,
    pub app: String,
    pub told: AiTold,
    pub ok: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiMetaPair {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiBlockAction {
    pub id: String,
    pub label: String,
    pub action: String,
    #[ts(type = "unknown")]
    pub payload: Value,
    pub primary: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiEntityCard {
    pub entity_kind: String,
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub status: Option<String>,
    pub tone: Option<String>,
    pub href: Option<String>,
    pub meta: Vec<AiMetaPair>,
    pub actions: Vec<AiBlockAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum AiVisualKind {
    Chart,
    Table,
    Diagram,
    KpiGrid,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiChartSeries {
    pub name: String,
    pub values: Vec<f64>,
    pub tone: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiVisualBlock {
    pub visual_kind: AiVisualKind,
    pub title: String,
    pub chart_type: Option<String>,
    pub labels: Vec<String>,
    pub series: Vec<AiChartSeries>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub diagram_source: Option<String>,
    pub exportable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiActionCard {
    pub token: String,
    pub tool: String,
    pub app: String,
    pub title: String,
    pub summary: String,
    pub fields: Vec<AiMetaPair>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AiBlock {
    Entity(AiEntityCard),
    Visual(AiVisualBlock),
    ActionPreview(AiActionCard),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiPendingAction {
    pub token: String,
    pub tool: String,
    pub app: String,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub preview: Option<AiBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiImageAttachment {
    pub label: String,
    pub data_url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiChatResponse {
    pub reply: String,
    pub notice: Option<AiNotice>,
    pub tool_calls: Vec<AiToolTrace>,
    pub pending_actions: Vec<AiPendingAction>,
    pub images: Vec<AiImageAttachment>,
    #[serde(default)]
    pub blocks: Vec<AiBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiConfirmRequest {
    pub token: String,
    pub approve: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiConfirmResponse {
    pub ok: bool,
    pub tool: String,
    pub told: AiTold,
    pub images: Vec<AiImageAttachment>,
    #[serde(default)]
    pub blocks: Vec<AiBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiBlockActionRequest {
    pub action: String,
    pub block_kind: String,
    #[ts(type = "unknown")]
    pub payload: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiBlockActionResponse {
    pub saved_as: String,
    pub href: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum AiStreamEvent {
    Delta { text: String },
    Trace { trace: AiToolTrace },
    Block { block: AiBlock },
    Pending { action: AiPendingAction },
    Image { image: AiImageAttachment },
    Done { response: AiChatResponse },
    Error { fault: AiFault },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum AiFault {
    KeyMissing,
    KeyRefused,
    ModelUnknown,
    TooMany,
    AddressRefused,
    Unreachable,
    Unreadable,
    ProviderFailed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiTestResult {
    pub fault: Option<AiFault>,
    pub models: Vec<String>,
}
