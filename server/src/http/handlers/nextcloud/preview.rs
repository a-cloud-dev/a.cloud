use acloud_base::Error;
use acloud_core::Cloud;
use acloud_nextcloud::Client;
use axum::http::HeaderMap;
use laravel::prelude::*;

use crate::http::Result;
use crate::http::handlers::file_thumbnails::{Rendition, thumbnail_response};
use crate::services::{Thumbnails, Visitor};
use crate::support::drive;

const SMALL: u32 = 256;
const LARGE: u32 = 1024;

#[laravel::query]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    file_id: Option<i64>,
    file: Option<String>,
    x: Option<u32>,
    y: Option<u32>,
}

pub async fn show(
    Authenticated(client): Authenticated<Client>,
    Query(preview): Query<Preview>,
    cloud: Inject<Cloud>,
    thumbnails: Inject<Thumbnails>,
    headers: HeaderMap,
) -> Result<axum::response::Response> {
    let user_id = client.user.id;
    let entry = match (preview.file_id, preview.file.as_deref()) {
        (Some(id), _) => drive::entry(&cloud, user_id, id).await?,
        (None, Some(path)) => {
            let segments: Vec<String> = path
                .split('/')
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect();
            drive::at_path(&cloud, user_id, &segments).await?
        }
        (None, None) => return Err(Error::NotFound.into()),
    };
    let wanted = preview.x.unwrap_or(SMALL).max(preview.y.unwrap_or(SMALL));
    let rendition = Rendition {
        size: Some(if wanted > SMALL { LARGE } else { SMALL }),
        v: None,
    };

    let by = (&*thumbnails, Visitor::Person(user_id));
    thumbnail_response(&cloud, by, &entry.node, &rendition, &headers).await
}
