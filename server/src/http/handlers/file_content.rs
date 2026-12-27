use acloud_core::Cloud;
use acloud_files::blobs::ReadShare;
use acloud_rights::zones::ClientAddress;
use axum::Extension;
use axum::http::{HeaderMap, Method};
use axum::response::Response;
use laravel::prelude::*;

use crate::http::Result;
use crate::support::content::{Stored, respond};
use crate::support::{Account, drive};

#[laravel::query]
pub struct Delivery {
    pub download: Option<u8>,
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    Query(delivery): Query<Delivery>,
    cloud: Inject<Cloud>,
    method: Method,
    headers: HeaderMap,
    address: Option<Extension<ClientAddress>>,
) -> Result<Response> {
    let transfer = cloud
        .transfers
        .acquire(Some(account.user.id), &client_of(address))?;
    let entry = drive::entry(&cloud, account.user.id, id).await?;
    let blob = entry.node.content()?;
    let stored = Stored {
        name: &entry.name,
        mime: &entry.node.mime,
        etag: &entry.node.etag,
        size: entry.node.size,
        blob,
        wants_download: delivery.download == Some(1),
    };

    Ok(respond(&cloud, stored, &method, &headers, transfer).await?)
}

pub fn share_of(cloud: &Cloud, address: Option<Extension<ClientAddress>>) -> ReadShare {
    cloud.transfers.share(None, &client_of(address))
}

pub fn client_of(address: Option<Extension<ClientAddress>>) -> String {
    address.map_or_else(|| "unknown".to_owned(), |Extension(found)| found.0)
}
