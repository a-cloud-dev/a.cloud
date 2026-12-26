use acloud_core::Cloud;
use acloud_files::{Of, empty_my_trash};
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
            trash_data(Cloud::clone(&cloud), account.user.id),
        ),
    ))
}

async fn trash_data(cloud: Cloud, user_id: i64) -> Result<Value> {
    let entries = views::file_entries(&drive::all(&cloud, user_id, Of::Trashed).await?);

    Ok(json!({ "collection": "trash", "entries": entries }))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    let mut tx = cloud.base.begin();
    empty_my_trash(&mut tx, &drive::person(&cloud, account.user.id)).await?;
    tx.commit().await?;

    Ok(Redirect::back())
}
