use acloud_base::Error;
use acloud_core::Cloud;
use acloud_files::previews::{self, Size};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::Response;
use laravel::prelude::*;

use crate::http::{Failure, Result};
use crate::services::{ThumbnailError, Thumbnails, Visitor};
use crate::support::Account;
use crate::support::thumbnails::can_thumbnail;

#[laravel::query]
pub struct Rendition {
    pub size: Option<u32>,
    pub v: Option<String>,
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    Query(rendition): Query<Rendition>,
    cloud: Inject<Cloud>,
    thumbnails: Inject<Thumbnails>,
    headers: HeaderMap,
) -> Result<Response> {
    let entry = cloud.files.find(account.user.id, id).await?;

    let by = (&*thumbnails, Visitor::Person(account.user.id));
    thumbnail_response(&cloud, by, &entry.node, &rendition, &headers).await
}

pub async fn thumbnail_response(
    cloud: &Cloud,
    (thumbnails, visitor): (&Thumbnails, Visitor),
    node: &acloud_core::files::Node,
    rendition: &Rendition,
    headers: &HeaderMap,
) -> Result<Response> {
    let size = if rendition.size == Some(1024) {
        1024
    } else {
        256
    };
    let blob = node.content()?;
    if !can_thumbnail(&node.mime, node.size) {
        return preview_response(cloud, node, size, headers).await;
    }
    let tag = format!("\"{blob}-{size}\"");
    let cache = if rendition.v.is_some() {
        "private, max-age=31536000, immutable"
    } else {
        "private, no-cache"
    };
    let base = Response::builder()
        .header(header::ETAG, &tag)
        .header(header::CACHE_CONTROL, cache)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        == Some(tag.as_str())
    {
        return Ok(base
            .status(StatusCode::NOT_MODIFIED)
            .body(axum::body::Body::empty())
            .map_err(into_failure)?);
    }
    let bytes = thumbnails
        .get(visitor, (cloud.files.blobs(), blob), size, &node.mime)
        .await
        .map_err(|error| match error {
            ThumbnailError::Source(error) => error.into(),
            _ => Failure::from(laravel::abort(404)),
        })?;

    Ok(base
        .header(header::CONTENT_TYPE, HeaderValue::from_static("image/webp"))
        .body(axum::body::Body::from(bytes))
        .map_err(into_failure)?)
}

async fn preview_response(
    cloud: &Cloud,
    node: &acloud_core::files::Node,
    size: u32,
    headers: &HeaderMap,
) -> Result<Response> {
    let size = if size == 1024 {
        Size::Large
    } else {
        Size::Small
    };
    let mut c = cloud.base.connection().await?;
    let bytes = previews::show(&mut c, node.id, &node.etag, size)
        .await?
        .ok_or(Error::NotFound)?;
    drop(c);
    let tag = format!("\"{}\"", blake3::hash(&bytes).to_hex());
    let base = Response::builder()
        .header(header::ETAG, &tag)
        .header(header::CACHE_CONTROL, "private, no-cache")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    let is_known = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        == Some(tag.as_str());
    let (base, body) = if is_known {
        (
            base.status(StatusCode::NOT_MODIFIED),
            axum::body::Body::empty(),
        )
    } else {
        (
            base.header(header::CONTENT_TYPE, HeaderValue::from_static("image/webp")),
            axum::body::Body::from(bytes),
        )
    };
    Ok(base.body(body).map_err(into_failure)?)
}

fn into_failure(error: axum::http::Error) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}
