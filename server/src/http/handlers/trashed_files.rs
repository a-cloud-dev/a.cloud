use acloud_core::Cloud;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::lazy_page;
use crate::support::{Account, views};

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "files/Collection",
        lazy_page(
            &["collection", "entries"],
            trash_data(Cloud::clone(&cloud), account.user.id),
        ),
    ))
}

async fn trash_data(cloud: Cloud, user_id: i64) -> Result<Value> {
    let entries = views::file_entries(&cloud.files.trashed(user_id).await?);

    Ok(json!({ "collection": "trash", "entries": entries }))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    cloud.files.empty_trash(account.user.id).await?;

    Ok(Redirect::back())
}
