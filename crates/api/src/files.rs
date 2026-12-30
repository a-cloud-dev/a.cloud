use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::account::Person;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub is_dir: bool,
    #[ts(type = "number")]
    pub size: i64,
    pub mime: String,
    pub etag: String,
    #[ts(type = "number")]
    pub modified_at: i64,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub trashed_at: Option<i64>,
    pub owner: Person,
    pub modified_by: Option<Person>,
    pub can_edit: bool,
    pub can_delete: bool,
    pub can_share: bool,
    pub is_mount: bool,
    pub is_starred: bool,
    pub is_shared: bool,
    pub has_thumbnail: bool,
    pub place: Option<FilePlace>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "lowercase")]
pub enum PlaceKind {
    Root,
    Folder,
    Team,
    Shared,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FilePlace {
    pub kind: PlaceKind,
    #[ts(type = "number | null")]
    pub id: Option<i64>,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "lowercase")]
pub enum LocationTop {
    Own,
    Shared,
    Team,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FileLocation {
    #[ts(type = "number")]
    pub id: i64,
    pub top: LocationTop,
    pub folders: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct Crumb {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FolderView {
    pub folder: FileEntry,
    pub crumbs: Vec<Crumb>,
    pub entries: Vec<FileEntry>,
    #[ts(type = "number")]
    pub total: i64,
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct EntryPage {
    pub data: Vec<FileEntry>,
    #[ts(type = "number")]
    pub total: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FileList {
    pub entries: Vec<FileEntry>,
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SelectedIds {
    #[ts(type = "number[]")]
    pub ids: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateFolderRequest {
    #[ts(type = "number")]
    pub parent_id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct RelocateRequest {
    #[ts(type = "number")]
    pub parent_id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FilesActionRequest {
    pub action: FilesAction,
    #[ts(type = "number[]")]
    pub ids: Vec<i64>,
    #[ts(type = "number", optional)]
    pub parent_id: Option<i64>,
    #[ts(optional)]
    pub names: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum FilesAction {
    Star,
    Unstar,
    Trash,
    Restore,
    Purge,
    Move,
    Copy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct TrashNotice {
    pub restorable: bool,
    pub owner: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FileVersion {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub size: i64,
    #[ts(type = "number")]
    pub modified_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FileComment {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number | null")]
    pub author_id: Option<i64>,
    pub author: Option<String>,
    pub body: String,
    #[ts(type = "number")]
    pub created_at: i64,
    pub can_delete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct NewFileComment {
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FileActivity {
    #[ts(type = "number")]
    pub id: i64,
    pub actor: Option<String>,
    pub kind: String,
    pub detail: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
}
