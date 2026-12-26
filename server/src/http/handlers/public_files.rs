use acloud_base::{Ctx, Error, only};
use acloud_core::Cloud;
use acloud_files::{Entry, Which, find};
use axum::http::{HeaderMap, Method};
use axum::response::Response;
use laravel::prelude::*;

use acloud_rights::zones::ClientAddress;
use axum::Extension;

use super::file_content::{Delivery, client_of};
use super::file_thumbnails::{Rendition, thumbnail_response};
use super::public_shares::opened;
use crate::http::Result;
use crate::services::{Thumbnails, Visitor};
use crate::support::content::{Stored, respond};

async fn shown(cloud: &Cloud, session: &Session, token: &str, id: i64) -> Result<Entry> {
    let opened = opened(cloud, session, token).await?;
    if !opened.is_open {
        return Err(Error::Forbidden.into());
    }
    let mut c = cloud.base.connection().await?;
    let ctx = Ctx::link(opened.id, &cloud.iam);
    Ok(only(find(&mut c, &ctx, Which::Ids(&[id])).await?)?)
}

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
    let entry = shown(&cloud, &session, &token, id).await?;
    let node = &entry.node;
    let blob = node.content()?;
    let stored = Stored {
        name: &entry.name,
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
    let entry = shown(&cloud, &session, &token, id).await?;

    let by = (&*thumbnails, Visitor::Address(client_of(address)));
    thumbnail_response(&cloud, by, &entry.node, &rendition, &headers).await
}
