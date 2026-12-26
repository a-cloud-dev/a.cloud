use acloud_core::Cloud;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::lazy_page;
use crate::support::{Account, places, views};

const LIMIT: i64 = 100;

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "files/Collection",
        lazy_page(
            &["collection", "entries"],
            recent_data(Cloud::clone(&cloud), account.user.id),
        ),
    ))
}

async fn recent_data(cloud: Cloud, user_id: i64) -> Result<Value> {
    let mut entries = views::file_entries(&cloud.files.recent(user_id, LIMIT).await?);
    places::fill(&cloud, user_id, &mut entries).await;

    Ok(json!({ "collection": "recent", "entries": entries }))
}
