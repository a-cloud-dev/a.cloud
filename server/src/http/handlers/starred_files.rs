use acloud_core::Cloud;
use acloud_files::Of;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::lazy_page;
use crate::support::{Account, drive, views};

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "files/Collection",
        lazy_page(
            &["collection", "entries"],
            starred_data(Cloud::clone(&cloud), account.user.id),
        ),
    ))
}

async fn starred_data(cloud: Cloud, user_id: i64) -> Result<Value> {
    let entries = views::file_entries(&drive::all(&cloud, user_id, Of::Starred).await?);

    Ok(json!({ "collection": "starred", "entries": entries }))
}
