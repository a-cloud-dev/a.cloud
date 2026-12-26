use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::account::Person;
use crate::files::FileEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum SuggestionReason {
    ModifiedByMe,
    ModifiedByOther,
    CreatedByMe,
    SharedWithMe,
    OpenedByMe,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub entry: FileEntry,
    pub reason: SuggestionReason,
    #[ts(type = "number")]
    pub at: i64,
    pub by: Option<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FilesHome {
    pub folders: Vec<FileEntry>,
    pub files: Vec<Suggestion>,
}
