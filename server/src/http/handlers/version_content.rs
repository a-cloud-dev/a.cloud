use acloud_base::{Ctx, only};
use acloud_core::Cloud;
use acloud_files::versions::{self, Of};
use acloud_rights::zones::ClientAddress;
use axum::Extension;
use axum::http::{HeaderMap, Method};
use axum::response::Response;
use laravel::prelude::*;

use crate::http::Result;
use crate::http::handlers::file_content::client_of;
use crate::support::content::{Stored, respond};
use crate::support::{Account, drive};

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    method: Method,
    headers: HeaderMap,
    address: Option<Extension<ClientAddress>>,
) -> Result<Response> {
    let transfer = cloud
        .transfers
        .acquire(Some(account.user.id), &client_of(address))?;
    let mut c = cloud.base.connection().await?;
    let ctx = Ctx::person(account.user.id, &cloud.iam);
    let version = only(versions::list(&mut c, &ctx, Of::Ids(&[id])).await?)?;
    drop(c);
    let entry = drive::entry(&cloud, account.user.id, version.node_id).await?;
    let stored = Stored {
        name: &entry.name,
        mime: &entry.node.mime,
        etag: &version.blob,
        size: version.size,
        blob: &version.blob,
        wants_download: true,
    };

    Ok(respond(&cloud, stored, &method, &headers, transfer).await?)
}
