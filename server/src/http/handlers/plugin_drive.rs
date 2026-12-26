use acloud_core::capabilities::{Capabilities, CapabilityError, Giving};
use acloud_dav::ClientAddress;
use acloud_runtime::Identity;
use axum::Extension;
use axum::http::{HeaderMap, Method};
use axum::response::Response;
use laravel::prelude::*;

use crate::http::handlers::file_content::client_of;
use crate::http::handlers::file_thumbnails::{Rendition, thumbnail_response};
use crate::http::handlers::plugin_api::caller;
use crate::http::handlers::plugin_files::{missing, opened};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::{Thumbnails, Visitor};
use crate::support::Account;
use crate::support::content::{self, Stored};

pub(crate) async fn show(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, viewer, presentation, node)): Params<(String, String, String, i64)>,
    method: Method,
    headers: HeaderMap,
    address: Option<Extension<ClientAddress>>,
    thumbnails: Inject<Thumbnails>,
) -> Result<Response> {
    let caller = caller(&account, &zone);
    if !matches!(&caller.identity, Identity::User(user) if **user == *viewer) {
        return Err(missing());
    }
    let (cloud, _flight) = opened(&plugin, &caller).await?;
    let by = Giving {
        scope: caller.scope.as_str(),
        tenant: caller.tenant.as_str(),
        plugin: &plugin,
        person: account.user.id,
    };
    let entry = Capabilities::new(cloud.db.clone())
        .with_files(cloud.iam.clone())
        .file_for_viewer(by, node)
        .await
        .map_err(|error| match error {
            CapabilityError::Unavailable => Failure::from(laravel::abort(503)),
            _ => missing(),
        })?;
    if presentation == "thumbnail" {
        let rendition = Rendition {
            size: None,
            v: None,
        };
        let by = (&*thumbnails, Visitor::Person(account.user.id));
        let entry = cloud.files.find(account.user.id, node).await?;
        return thumbnail_response(&cloud, by, &entry.node, &rendition, &headers).await;
    }
    let blob = entry.node.content()?;
    let transfer = cloud
        .transfers
        .acquire(Some(account.user.id), &client_of(address))?;
    let stored = Stored {
        name: &entry.name,
        mime: &entry.node.mime,
        etag: &entry.node.etag,
        size: entry.node.size,
        blob,
        wants_download: presentation == "download",
    };
    Ok(content::respond(&cloud, stored, &method, &headers, transfer).await?)
}
