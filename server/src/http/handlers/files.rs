use acloud_api::FileEntry;
use acloud_base::Error;
use acloud_base::client_body;
use acloud_core::Cloud;
use acloud_files::uploads::Space;
use acloud_files::{Clash, To, no_room, require_writable, room};
use acloud_rights::zones::ClientAddress;
use axum::Extension;
use axum::body::Body;
use axum::http::{HeaderMap, header};
use laravel::prelude::*;

use super::file_content::client_of;
use crate::http::Result;
use crate::support::{Account, drive, views};

#[laravel::query]
#[serde(rename_all = "camelCase")]
pub struct Upload {
    parent_id: i64,
    name: String,
    modified_at: Option<i64>,
    on_conflict: Option<Conflict>,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Conflict {
    Rename,
    Replace,
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> Result<Json<FileEntry>> {
    let entry = drive::entry(&cloud, account.user.id, id).await?;

    Ok(Json(views::file_entry(&entry)))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Query(upload): Query<Upload>,
    cloud: Inject<Cloud>,
    address: Option<Extension<ClientAddress>>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response> {
    let user_id = account.user.id;
    let transfer = cloud
        .transfers
        .acquire(Some(user_id), &client_of(address))?;
    let ctx = drive::person(&cloud, user_id);
    let mut c = cloud.base.connection().await?;
    let limit = room(&mut c, &ctx, upload.parent_id).await?;
    let replaces = matches!(upload.on_conflict, Some(Conflict::Replace));
    let target = (upload.parent_id, upload.name.as_str());
    require_writable(&mut c, &ctx, target, replaces).await?;
    drop(c);
    let space = Space {
        limit,
        declared: headers
            .get(header::CONTENT_LENGTH)
            .and_then(|length| length.to_str().ok()?.parse().ok()),
    };
    let chunks = client_body(body.into_data_stream());
    let stored = cloud.uploads.put_whole(user_id, chunks, space, ()).await;
    let blob = match stored {
        Ok((blob, ())) => blob,
        Err(Error::QuotaExceeded) => {
            let mut c = cloud.base.connection().await?;
            return Err(no_room(&mut c, &ctx, upload.parent_id).await?.into());
        }
        Err(error) => return Err(error.into()),
    };
    drop(transfer);
    let to = To::Folder {
        id: upload.parent_id,
        name: &upload.name,
        clash: match upload.on_conflict {
            Some(Conflict::Replace) => Clash::Reuse,
            Some(Conflict::Rename) => Clash::Rename,
            None => Clash::Refuse,
        },
    };
    let written = match drive::put_at(&cloud, user_id, to, &blob, upload.modified_at).await {
        Err(Error::AlreadyExists(_)) if upload.on_conflict.is_none() => {
            return Err(laravel::abort_with(409, "already_exists").into());
        }
        written => written?,
    };
    let status = if written.is_created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };

    Ok((status, Json(views::file_entry(&written.entry))).into_response())
}
