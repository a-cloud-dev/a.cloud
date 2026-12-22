use std::collections::BTreeMap;

use acloud_api as api;
use acloud_core::home::{AdminNote, HomeParts, Waiting};

use super::views;

fn waiting(item: Waiting) -> api::WaitingItem {
    match item {
        Waiting::Shared {
            id,
            file_id,
            name,
            by,
            at,
            is_dir,
        } => api::WaitingItem::Shared {
            id: format!("shared-{id}"),
            file_id,
            name,
            by,
            at,
            is_dir,
        },
        Waiting::Notice {
            id,
            kind,
            message,
            at,
        } => api::WaitingItem::Notice {
            id: format!("notice-{id}"),
            notice_kind: kind,
            details: serde_json::from_str::<BTreeMap<String, String>>(&message).unwrap_or_default(),
            at,
        },
        Waiting::Storage {
            used_bytes,
            quota_bytes,
        } => api::WaitingItem::Storage {
            id: "storage".to_owned(),
            used_bytes,
            quota_bytes,
        },
    }
}

fn note(found: AdminNote) -> api::AdminNote {
    api::AdminNote {
        kind: found.kind,
        details: found.details,
    }
}

pub fn home(parts: HomeParts, start_page: String) -> api::HomeView {
    api::HomeView {
        waiting: parts
            .waiting
            .map(|items| items.into_iter().map(waiting).collect()),
        recent: parts.recent.map(|entries| views::file_entries(&entries)),
        notes: parts
            .notes
            .map(|notes| notes.into_iter().map(note).collect()),
        start_page,
    }
}
