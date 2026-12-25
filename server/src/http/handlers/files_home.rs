use std::collections::HashSet;

use acloud_api::{FilesHome, Person, Suggestion, SuggestionReason};
use acloud_core::Cloud;
use acloud_core::files::Entry;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::task;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::lazy_page;
use crate::support::{Account, places, views};

const RECENT_FETCH: i64 = 40;
const FILE_LIMIT: usize = 12;
const FOLDER_LIMIT: usize = 8;
const FOLDER_CONCURRENCY: usize = 4;

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "files/Home",
        lazy_page(&["home"], home_data(Cloud::clone(&cloud), account.user.id)),
    ))
}

async fn home_data(cloud: Cloud, me: i64) -> Result<Value> {
    let (recent, shared) = task::join!(
        cloud.files.recent(me, RECENT_FETCH),
        cloud.files.shared_with(me)
    );
    let (recent, shared) = (recent?, shared?);
    let mut files = suggestions(me, &recent, &shared);
    let mut entries: Vec<acloud_api::FileEntry> =
        files.iter().map(|found| found.entry.clone()).collect();
    let (folders, ()) = tokio::join!(
        folders_in_use(&cloud, me, &recent),
        places::fill(&cloud, me, &mut entries),
    );
    for (found, entry) in files.iter_mut().zip(entries) {
        found.entry.place = entry.place;
    }
    let home = FilesHome { folders, files };

    Ok(json!({ "home": home }))
}

async fn folders_in_use(cloud: &Cloud, me: i64, recent: &[Entry]) -> Vec<acloud_api::FileEntry> {
    let mut seen = HashSet::new();
    let parents: Vec<i64> = recent
        .iter()
        .filter_map(|entry| entry.node.parent_id)
        .filter(|id| seen.insert(*id))
        .take(FOLDER_LIMIT + 1)
        .collect();
    let found = task::map(parents, FOLDER_CONCURRENCY, async |id| {
        Ok::<_, laravel::Error>(cloud.files.find(me, id).await.ok())
    })
    .await
    .unwrap_or_default();

    found
        .into_iter()
        .flatten()
        .filter(|folder| folder.node.parent_id.is_some() && folder.node.is_dir)
        .take(FOLDER_LIMIT)
        .map(|folder| views::file_entry(&folder))
        .collect()
}

fn suggestions(me: i64, recent: &[Entry], shared: &[Entry]) -> Vec<Suggestion> {
    let mut seen = HashSet::new();
    let mut all: Vec<Suggestion> = recent
        .iter()
        .map(|entry| from_recent(me, entry))
        .chain(
            shared
                .iter()
                .filter(|entry| !entry.node.is_dir)
                .map(from_shared),
        )
        .filter(|suggestion| seen.insert(suggestion.entry.id))
        .collect();
    all.sort_by_key(|suggestion| std::cmp::Reverse(suggestion.at));
    all.truncate(FILE_LIMIT);

    all
}

fn from_recent(me: i64, entry: &Entry) -> Suggestion {
    let node = &entry.node;
    let editor = views::modified_by(entry);
    let (reason, by) = match editor {
        Some(person) if person.id != me => (SuggestionReason::ModifiedByOther, Some(person)),
        _ if node.owner_id != me => (SuggestionReason::ModifiedByOther, None),
        _ if node.created_at == node.mtime => (SuggestionReason::CreatedByMe, None),
        _ => (SuggestionReason::ModifiedByMe, None),
    };

    Suggestion {
        entry: views::file_entry(entry),
        reason,
        at: node.mtime,
        by,
    }
}

fn from_shared(entry: &Entry) -> Suggestion {
    let owner = Person {
        id: entry.node.owner_id,
        username: entry.owner_username.clone(),
        display_name: entry.owner_name.clone(),
    };

    Suggestion {
        entry: views::file_entry(entry),
        reason: SuggestionReason::SharedWithMe,
        at: entry.node.mtime,
        by: Some(owner),
    }
}
