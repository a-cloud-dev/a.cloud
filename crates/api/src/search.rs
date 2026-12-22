use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

use crate::account::Person;
use crate::calendar::CalendarEventView;
use crate::calendar_requests::Occurrence;
use crate::files::FileEntry;
use crate::wiki::WikiPageHit;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CalendarSearchHit {
    pub event: CalendarEventView,
    pub occurrence: Occurrence,
    pub is_past: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CalendarSearchAnswer {
    pub hits: Vec<CalendarSearchHit>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchAnswer {
    pub files: Vec<FileEntry>,
    pub people: Vec<Person>,
    pub events: Vec<CalendarSearchHit>,
    pub pages: Vec<WikiPageHit>,
    pub late: Vec<String>,
    pub groups: Vec<SearchGroup>,
    pub facets: SearchFacets,
    pub parsed: Vec<SearchChip>,
    pub semantic: bool,
    pub reranked: bool,
    #[ts(type = "number")]
    pub took_ms: u64,
    pub next_cursor: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum SearchKind {
    File,
    Wiki,
    Issue,
    Mail,
    Chat,
    Event,
    Contact,
    Person,
    Plugin,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchSnippet {
    pub text: String,
    pub marks: Vec<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub kind: SearchKind,
    #[ts(type = "number")]
    pub id: i64,
    pub title: String,
    pub path: String,
    pub snippet: Option<SearchSnippet>,
    #[ts(type = "number | null")]
    pub author_id: Option<i64>,
    pub author_name: Option<String>,
    #[ts(type = "number")]
    pub modified_at: i64,
    pub score: f64,
    pub open: String,
    pub container: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchGroup {
    pub kind: SearchKind,
    pub hits: Vec<SearchHit>,
    pub total: u32,
    pub approximate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchKindCount {
    pub kind: SearchKind,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchPersonCount {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchDateCount {
    pub label: String,
    pub count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchFacets {
    pub kinds: Vec<SearchKindCount>,
    pub people: Vec<SearchPersonCount>,
    pub dates: Vec<SearchDateCount>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchChip {
    pub operator: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchEmbeddingSettings {
    pub enabled: bool,
    pub remote: bool,
    pub endpoint: String,
    pub model: String,
    pub rerank: bool,
    #[ts(type = "number | null")]
    pub confirmed_by: Option<i64>,
    pub kinds: Vec<SearchKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchBacklog {
    #[ts(type = "number")]
    pub pending: i64,
    #[ts(type = "number")]
    pub claimed: i64,
    #[ts(type = "number")]
    pub dead: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchBackfill {
    pub running: bool,
    #[ts(type = "number")]
    pub queued: i64,
    #[ts(type = "number")]
    pub total: i64,
    pub source: String,
    #[ts(type = "number")]
    pub started_at: i64,
    #[ts(type = "number")]
    pub finished_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SearchSettings {
    pub embeddings: SearchEmbeddingSettings,
    pub backlog: SearchBacklog,
    pub backfill: SearchBackfill,
    pub vectors_available: bool,
    pub embedder_available: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdateSearchEmbeddings {
    pub enabled: bool,
    pub remote: bool,
    pub endpoint: String,
    pub model: String,
    pub rerank: bool,
    pub confirm_remote: bool,
    pub kinds: Option<Vec<SearchKind>>,
}

pub fn export_search_types(config: &Config) -> Result<(), ExportError> {
    CalendarSearchHit::export_all(config)?;
    CalendarSearchAnswer::export_all(config)?;
    SearchAnswer::export_all(config)?;
    SearchKind::export_all(config)?;
    SearchSnippet::export_all(config)?;
    SearchHit::export_all(config)?;
    SearchGroup::export_all(config)?;
    SearchKindCount::export_all(config)?;
    SearchPersonCount::export_all(config)?;
    SearchDateCount::export_all(config)?;
    SearchFacets::export_all(config)?;
    SearchChip::export_all(config)?;
    SearchEmbeddingSettings::export_all(config)?;
    SearchBacklog::export_all(config)?;
    SearchBackfill::export_all(config)?;
    SearchSettings::export_all(config)?;
    UpdateSearchEmbeddings::export_all(config)?;
    Ok(())
}
