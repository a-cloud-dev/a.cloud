use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::{Config, ExportError, TS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum AiProviderKind {
    Ollama,
    OllamaCloud,
    OpenAi,
    Anthropic,
    Gemini,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum AiConfirmationPolicy {
    WriteOnly,
    Always,
    Never,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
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
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiPublicStatus {
    pub enabled: bool,
    pub provider: AiProviderKind,
    pub model: String,
    pub confirmation: AiConfirmationPolicy,
    pub disabled_apps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiContext {
    pub app: String,
    pub path: String,
    pub title: Option<String>,
    #[ts(type = "number | null")]
    pub file_id: Option<i64>,
    pub file_kind: Option<String>,
    pub room_id: Option<String>,
    #[ts(type = "number | null")]
    pub thread_id: Option<i64>,
    #[ts(type = "number | null")]
    pub page_id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiHistoryItem {
    pub role: String,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiChatRequest {
    pub messages: Vec<AiHistoryItem>,
    pub context: AiContext,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiToolTrace {
    pub id: String,
    pub tool: String,
    pub app: String,
    pub summary: String,
    pub ok: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiMetaPair {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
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
#[ts(export_to = "api.ts")]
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
#[ts(export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum AiVisualKind {
    Chart,
    Table,
    Diagram,
    KpiGrid,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiChartSeries {
    pub name: String,
    pub values: Vec<f64>,
    pub tone: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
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
#[ts(export_to = "api.ts")]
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
#[ts(export_to = "api.ts")]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AiBlock {
    Entity(AiEntityCard),
    Visual(AiVisualBlock),
    ActionPreview(AiActionCard),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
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
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiImageAttachment {
    pub label: String,
    pub data_url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiChatResponse {
    pub reply: String,
    pub tool_calls: Vec<AiToolTrace>,
    pub pending_actions: Vec<AiPendingAction>,
    pub images: Vec<AiImageAttachment>,
    #[serde(default)]
    pub blocks: Vec<AiBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiConfirmRequest {
    pub token: String,
    pub approve: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiConfirmResponse {
    pub ok: bool,
    pub tool: String,
    pub summary: String,
    pub images: Vec<AiImageAttachment>,
    #[serde(default)]
    pub blocks: Vec<AiBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiBlockActionRequest {
    pub action: String,
    pub block_kind: String,
    #[ts(type = "unknown")]
    pub payload: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiBlockActionResponse {
    pub ok: bool,
    pub message: String,
    pub href: Option<String>,
    #[ts(type = "unknown")]
    pub data: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum AiStreamEvent {
    Delta { text: String },
    Trace { trace: AiToolTrace },
    Block { block: AiBlock },
    Pending { action: AiPendingAction },
    Image { image: AiImageAttachment },
    Done { response: AiChatResponse },
    Error { message: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AiTestResult {
    pub ok: bool,
    pub message: String,
    pub models: Vec<String>,
}

pub fn export_ai_types(config: &Config) -> Result<(), ExportError> {
    AiProviderKind::export_all(config)?;
    AiConfirmationPolicy::export_all(config)?;
    AiSettingsView::export_all(config)?;
    AiPublicStatus::export_all(config)?;
    AiContext::export_all(config)?;
    AiHistoryItem::export_all(config)?;
    AiChatRequest::export_all(config)?;
    AiToolTrace::export_all(config)?;
    AiMetaPair::export_all(config)?;
    AiBlockAction::export_all(config)?;
    AiEntityCard::export_all(config)?;
    AiVisualKind::export_all(config)?;
    AiChartSeries::export_all(config)?;
    AiVisualBlock::export_all(config)?;
    AiActionCard::export_all(config)?;
    AiBlock::export_all(config)?;
    AiPendingAction::export_all(config)?;
    AiImageAttachment::export_all(config)?;
    AiChatResponse::export_all(config)?;
    AiConfirmRequest::export_all(config)?;
    AiConfirmResponse::export_all(config)?;
    AiBlockActionRequest::export_all(config)?;
    AiBlockActionResponse::export_all(config)?;
    AiStreamEvent::export_all(config)?;
    AiTestResult::export_all(config)?;
    Ok(())
}
