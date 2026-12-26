use acloud_api::FileEntry;
use acloud_base::Error;
use acloud_base::client_body;
use acloud_core::Cloud;
use acloud_core::files::{Condition, Put};
use acloud_dav::ClientAddress;
use acloud_files::uploads::Space;
use axum::Extension;
use axum::body::Body;
use axum::http::{HeaderMap, header};
use laravel::prelude::*;

use super::file_content::client_of;
use crate::http::Result;
use crate::support::{Account, names, views};

const MAX_RENAME_ATTEMPTS: u32 = 500;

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
    let entry = cloud.files.find(account.user.id, id).await?;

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
    let limit = cloud.files.upload_limit(user_id, upload.parent_id).await?;
    let space = Space {
        limit,
        declared: headers
            .get(header::CONTENT_LENGTH)
            .and_then(|length| length.to_str().ok()?.parse().ok()),
    };
    let chunks = client_body(body.into_data_stream());
    let blob = match cloud.uploads.put_whole(user_id, chunks, space, ()).await {
        Ok((blob, ())) => blob,
        Err(error) => return Err(cloud.files.name_quota(upload.parent_id, error).await.into()),
    };
    drop(transfer);
    let put = Put {
        mtime: upload.modified_at,
        ..Put::new(upload.parent_id, upload.name.clone(), blob)
    };
    let written = match upload.on_conflict {
        Some(Conflict::Replace) => cloud.files.put(user_id, put).await?,
        Some(Conflict::Rename) => put_renaming(&cloud, user_id, put).await?,
        None => put_new(&cloud, user_id, put).await?,
    };
    let status = if written.is_created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };

    Ok((status, Json(views::file_entry(&written.entry))).into_response())
}

async fn put_new(cloud: &Cloud, user_id: i64, put: Put) -> Result<acloud_core::files::Written> {
    let candidate = Put {
        condition: Condition::MustNotExist,
        ..put
    };
    match cloud.files.put(user_id, candidate).await {
        Err(Error::AlreadyExists(_) | Error::Changed) => {
            Err(laravel::abort_with(409, "already_exists").into())
        }
        outcome => Ok(outcome?),
    }
}

async fn put_renaming(
    cloud: &Cloud,
    user_id: i64,
    put: Put,
) -> acloud_base::Result<acloud_core::files::Written> {
    let original = put.name.clone();
    for attempt in 0..=MAX_RENAME_ATTEMPTS {
        let name = if attempt == 0 {
            original.clone()
        } else {
            names::numbered(&original, attempt)
        };
        let candidate = Put {
            name,
            condition: Condition::MustNotExist,
            ..put.clone()
        };
        match cloud.files.put(user_id, candidate).await {
            Err(Error::AlreadyExists(_) | Error::Changed) => {}
            outcome => return outcome,
        }
    }

    Err(Error::AlreadyExists(original))
}
