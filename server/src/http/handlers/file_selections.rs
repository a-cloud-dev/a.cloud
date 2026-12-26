use acloud_api::SelectedIds;
use acloud_base::Error;
use acloud_core::Cloud;
use laravel::prelude::*;

use crate::http::Result;
use crate::support::Account;
use crate::support::listing::Listing;

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Query(listing): Query<Listing>,
    cloud: Inject<Cloud>,
) -> Result<Json<SelectedIds>> {
    let folder = listing
        .folder_id
        .ok_or_else(|| Error::invalid("folderId", "required"))?;
    let ids = cloud
        .files
        .select_children(account.user.id, folder, &listing.page())
        .await?;

    Ok(Json(SelectedIds { ids }))
}
