use acloud_api::{EntryPage, FileEntry};
use laravel::inertia::{ProvidesScrollMetadata, ScrollMetadata};
use serde::Serialize;

pub const CURSOR: &str = "after";

#[derive(Serialize)]
pub struct EntryScroll {
    #[serde(flatten)]
    page: EntryPage,
    #[serde(skip)]
    after: Option<String>,
    #[serde(skip)]
    next: Option<String>,
}

impl EntryScroll {
    pub fn new(
        entries: Vec<FileEntry>,
        total: i64,
        after: Option<String>,
        next: Option<String>,
    ) -> Self {
        Self {
            page: EntryPage {
                data: entries,
                total,
            },
            after,
            next,
        }
    }
}

impl ProvidesScrollMetadata for EntryScroll {
    fn scroll_metadata(&self) -> ScrollMetadata {
        ScrollMetadata::cursors(CURSOR, None, self.next.clone(), self.after.clone())
    }
}
