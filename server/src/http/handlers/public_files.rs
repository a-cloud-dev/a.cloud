use acloud_base::Error;
use acloud_core::Cloud;
use axum::http::{HeaderMap, Method};
use axum::response::Response;
use laravel::prelude::*;

use acloud_dav::ClientAddress;
use axum::Extension;

use super::file_content::{Delivery, client_of};
use super::file_thumbnails::{Rendition, thumbnail_response};
use super::public_shares::is_open;
use crate::http::Result;
use crate::services::{Thumbnails, Visitor};
use crate::support::content::{Stored, respond};

pub async fn content(
    Params((token, id)): Params<(String, i64)>,
    Query(delivery): Query<Delivery>,
    session: Session,
    cloud: Inject<Cloud>,
    method: Method,
    headers: HeaderMap,
    address: Option<Extension<ClientAddress>>,
) -> Result<Response> {
    let transfer = cloud.transfers.acquire(None, &client_of(address))?;
    if !is_open(&cloud, &session, &token).await? {
        return Err(Error::Forbidden.into());
    }
    let found = cloud.shares.link_find(&token, id).await?;
    let node = &found.entry.node;
    let blob = node.content()?;
    let stored = Stored {
        name: &found.entry.name,
        mime: &node.mime,
        etag: &node.etag,
        size: node.size,
        blob,
        wants_download: delivery.download == Some(1),
    };

    Ok(respond(&cloud, stored, &method, &headers, transfer).await?)
}

pub async fn thumbnail(
    Params((token, id)): Params<(String, i64)>,
    Query(rendition): Query<Rendition>,
    session: Session,
    cloud: Inject<Cloud>,
    thumbnails: Inject<Thumbnails>,
    address: Option<Extension<ClientAddress>>,
    headers: HeaderMap,
) -> Result<Response> {
    let address = client_of(address);
    let _transfer = cloud.transfers.acquire(None, &address)?;
    if !is_open(&cloud, &session, &token).await? {
        return Err(Error::Forbidden.into());
    }
    let found = cloud.shares.link_find(&token, id).await?;

    let by = (&*thumbnails, Visitor::Address(address));
    thumbnail_response(&cloud, by, &found.entry.node, &rendition, &headers).await
}
