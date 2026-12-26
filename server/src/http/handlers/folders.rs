use std::sync::Arc;

use acloud_core::Cloud;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::http::Result;
use crate::support::listing::Listing;
use crate::support::props::lazy_page;
use crate::support::{Account, folder_view};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NewFolder {
    #[validate(required.message("required"), min_value(1).message("min_value::min"))]
    parent_id: i64,
    #[validate(required.message("required"), max_length(255).message("max_length::max"))]
    name: String,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Query(listing): Query<Listing>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    let root = cloud.files.root(account.user.id).await?;

    folder_page(&cloud, account.user.id, root.node.id, listing).await
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    Query(listing): Query<Listing>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    folder_page(&cloud, account.user.id, id, listing).await
}

async fn folder_page(
    cloud: &Cloud,
    user_id: i64,
    folder_id: i64,
    listing: Listing,
) -> Result<Page> {
    listing.page().validate()?;
    let source = cloud.clone();
    let turn = Arc::new(Mutex::new(()));
    let after_the_head = Arc::clone(&turn);
    let entries = inertia::scroll_with(async move || {
        let _turn = after_the_head.lock().await;
        folder_view::entry_scroll(&source, user_id, folder_id, &listing.page()).await
    });

    Ok(inertia::render(
        "files/Folder",
        lazy_page(
            &["folder", "crumbs"],
            folder_data(cloud.clone(), user_id, folder_id, turn),
        )
        .with("entries", entries),
    ))
}

async fn folder_data(
    cloud: Cloud,
    user_id: i64,
    folder_id: i64,
    turn: Arc<Mutex<()>>,
) -> Result<Value> {
    let _turn = turn.lock().await;
    let head = folder_view::folder_head(&cloud, user_id, folder_id).await?;

    Ok(json!({ "folder": head.folder, "crumbs": head.crumbs }))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewFolder>,
) -> Result<Redirect> {
    cloud
        .files
        .create_dir(account.user.id, input.parent_id, &input.name)
        .await
        .map_err(|error| crate::http::Failure::on_field(error, "name"))?;

    Ok(Redirect::back())
}
