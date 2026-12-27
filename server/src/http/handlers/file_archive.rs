use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::transfers::guarded;
use acloud_files::archive::MAX_CHOSEN;
use acloud_rights::zones::ClientAddress;
use axum::Extension;
use laravel::http::Download;
use laravel::prelude::*;

use super::file_content::client_of;
use crate::http::Result;
use crate::support::{Account, archive};

#[laravel::query]
pub struct Selection {
    ids: String,
}

fn parse(text: &str) -> std::result::Result<Vec<i64>, Error> {
    let ids: Vec<i64> = text
        .split(',')
        .filter(|part| !part.is_empty())
        .map(str::parse)
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| Error::invalid("ids", "ids are numbers separated by commas"))?;
    if ids.is_empty() || ids.len() > MAX_CHOSEN {
        return Err(Error::invalid("ids", "choose between 1 and 5000 entries"));
    }

    Ok(ids)
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Query(selection): Query<Selection>,
    cloud: Inject<Cloud>,
    address: Option<Extension<ClientAddress>>,
) -> Result<Download> {
    let user = account.user.id;
    let transfer = cloud.transfers.acquire(Some(user), &client_of(address))?;
    let plan = archive::plan(&cloud, user, &parse(&selection.ids)?).await?;
    let parts = archive::stream(&cloud, user, transfer.share(), plan);
    let parts = guarded(Box::pin(parts), transfer);

    Ok(Download::try_stream("files.zip", parts).with_header("x-content-type-options", "nosniff"))
}
