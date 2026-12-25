use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

use crate::files::FileEntry;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WaitingItem {
    #[serde(rename_all = "camelCase")]
    Shared {
        id: String,
        #[ts(type = "number")]
        file_id: i64,
        name: String,
        by: String,
        #[ts(type = "number")]
        at: i64,
        is_dir: bool,
    },
    #[serde(rename_all = "camelCase")]
    Notice {
        id: String,
        notice_kind: String,
        details: BTreeMap<String, String>,
        #[ts(type = "number")]
        at: i64,
    },
    #[serde(rename_all = "camelCase")]
    Storage {
        id: String,
        #[ts(type = "number")]
        used_bytes: i64,
        #[ts(type = "number")]
        quota_bytes: i64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminNote {
    pub kind: String,
    pub details: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct HomeView {
    pub waiting: Option<Vec<WaitingItem>>,
    pub recent: Option<Vec<FileEntry>>,
    pub notes: Option<Vec<AdminNote>>,
    pub start_page: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AgendaEntry {
    pub app: String,
    pub title: String,
    pub detail: String,
    pub href: String,
    #[ts(type = "number | null")]
    pub starts_at: Option<i64>,
    pub is_ongoing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StartPageRequest {
    pub page: String,
}

pub fn export_start_types(config: &Config) -> Result<(), ExportError> {
    WaitingItem::export_all(config)?;
    AdminNote::export_all(config)?;
    AgendaEntry::export_all(config)?;
    HomeView::export_all(config)?;
    StartPageRequest::export_all(config)?;
    crate::files::SelectedIds::export_all(config)?;
    crate::files::PlaceKind::export_all(config)?;
    crate::files::FilePlace::export_all(config)?;

    Ok(())
}
