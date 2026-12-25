use std::collections::BTreeMap;

use acloud_api as api;
use acloud_core::home::{AdminNote, HomeParts, Waiting};
use acloud_core::profile::Day;

use super::{plugin_page, views};
use crate::services::component_runtime::AgendaItem;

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

fn agenda_entry(item: AgendaItem, day: Day) -> Option<api::AgendaEntry> {
    let is_later = item.starts_at.is_some_and(|at| at >= day.end);
    if is_later || item.title.trim().is_empty() {
        return None;
    }
    Some(api::AgendaEntry {
        href: plugin_page::address(&item.plugin, &item.path)?,
        app: item.plugin,
        title: item.title,
        detail: item.detail,
        starts_at: item.starts_at,
        is_ongoing: item.starts_at.is_some_and(|at| at < day.start),
    })
}

pub(crate) fn agenda(items: Vec<AgendaItem>, day: Day) -> Vec<api::AgendaEntry> {
    let mut entries: Vec<_> = items
        .into_iter()
        .filter_map(|item| agenda_entry(item, day))
        .collect();
    entries.sort_by_key(|entry| entry.starts_at);
    entries
}
