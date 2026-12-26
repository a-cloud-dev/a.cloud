use acloud_api::{FilesHome, SuggestionReason};
use acloud_core::Cloud;
use acloud_files::suggestions::{Reason, Suggestion, suggestions};
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::lazy_page;
use crate::support::{Account, drive, places, views};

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
    let mut c = cloud.base.connection().await?;
    let found = suggestions(&mut c, &drive::person(&cloud, me)).await?;
    drop(c);
    let mut entries: Vec<acloud_api::FileEntry> = found
        .files
        .iter()
        .map(|one| views::file_entry(&one.entry))
        .collect();
    places::fill(&cloud, me, &mut entries).await;
    let home = FilesHome {
        folders: views::file_entries(&found.folders),
        files: found.files.iter().zip(entries).map(view).collect(),
    };

    Ok(json!({ "home": home }))
}

fn view((found, entry): (&Suggestion, acloud_api::FileEntry)) -> acloud_api::Suggestion {
    acloud_api::Suggestion {
        entry,
        reason: match found.reason {
            Reason::ModifiedByMe => SuggestionReason::ModifiedByMe,
            Reason::ModifiedByOther => SuggestionReason::ModifiedByOther,
            Reason::CreatedByMe => SuggestionReason::CreatedByMe,
            Reason::SharedWithMe => SuggestionReason::SharedWithMe,
        },
        at: found.entry.node.mtime,
        by: found.by.as_ref().map(views::known),
    }
}
