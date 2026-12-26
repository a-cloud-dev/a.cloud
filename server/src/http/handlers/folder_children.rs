use acloud_api::FolderView;
use acloud_core::Cloud;
use laravel::prelude::*;

use crate::http::Result;
use crate::support::listing::Listing;
use crate::support::{Account, drive, folder_view};

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    Query(listing): Query<Listing>,
    cloud: Inject<Cloud>,
) -> Result<Json<FolderView>> {
    let ctx = drive::person(&cloud, account.user.id);
    Ok(Json(
        folder_view::folder_view(&cloud, &ctx, id, &listing).await?,
    ))
}
