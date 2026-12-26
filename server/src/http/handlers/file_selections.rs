use acloud_api::SelectedIds;
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_files::{Of, select};
use laravel::prelude::*;

use crate::http::Result;
use crate::support::listing::Listing;
use crate::support::{Account, drive};

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Query(listing): Query<Listing>,
    cloud: Inject<Cloud>,
) -> Result<Json<SelectedIds>> {
    let folder = listing
        .folder_id
        .ok_or_else(|| Error::invalid("folderId", "required"))?;
    let view = listing.view()?;
    let mut c = cloud.base.connection().await?;
    let ctx = drive::person(&cloud, account.user.id);
    let ids = select(&mut c, &ctx, Of::Folder(folder), &view).await?;

    Ok(Json(SelectedIds { ids }))
}
