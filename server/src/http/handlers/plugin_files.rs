use acloud_base::{Error as CoreError, client_body};
use std::collections::HashSet;

use acloud_core::Cloud;
use acloud_platform::{Host, PluginBlob, Uploader};
use acloud_rights::Error as CapabilityError;
use acloud_rights::zones::ClientAddress;
use acloud_runtime::{Caller, Identity};
use axum::Extension;
use axum::body::Body;
use axum::http::{HeaderMap, Method, header};
use axum::response::Response;
use futures_util::TryStreamExt;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde::Serialize;

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::handlers::file_content::client_of;
use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::handlers::plugin_drive;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{Engine, Flight};
use crate::support::Account;
use crate::support::content::{self, Stored};
use crate::support::plugin_page::{Presentation, ShownFile, Source};

pub const MAX_FILES_PER_VISIT: usize = 20;
const LINK_MINUTES: i32 = 60;

#[laravel::query]
pub struct Named {
    #[default]
    name: String,
}

#[derive(Debug, Serialize)]
pub struct Uploaded {
    id: String,
    name: String,
    size: u64,
}

pub(crate) async fn upload(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    Query(named): Query<Named>,
    address: Option<Extension<ClientAddress>>,
    headers: HeaderMap,
    body: Body,
) -> Result<Json<Uploaded>> {
    refuse_other_sites(&headers)?;
    let caller = caller(&account, &zone);
    let (cloud, _flight) = opened(&plugin, &caller).await?;
    let _transfer = cloud
        .transfers
        .acquire(Some(account.user.id), &client_of(address))?;
    let media = media_type(&headers)?;
    let host = laravel::resolve::<Host>().await?;
    let by = uploader(&plugin, &caller)?;
    let name = file_name(&named.name)?;
    let mut upload = host
        .uploads
        .start(by, name, &media)
        .await
        .map_err(refused)?;
    let mut chunks = client_body(body.into_data_stream());
    while let Some(chunk) = chunks
        .try_next()
        .await
        .map_err(|broken| Failure::from(CoreError::from(broken)))?
    {
        upload.write(&chunk).await.map_err(refused)?;
    }
    let stored = host.uploads.accept(by, upload).await.map_err(refused)?;
    Ok(Json(Uploaded {
        id: stored.id,
        name: stored.name,
        size: stored.size,
    }))
}

pub(crate) async fn show(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, viewer, presentation, blob)): Params<(String, String, String, String)>,
    method: Method,
    headers: HeaderMap,
    address: Option<Extension<ClientAddress>>,
) -> Result<Response> {
    let caller = caller(&account, &zone);
    if !matches!(&caller.identity, Identity::User(user) if **user == *viewer) {
        return Err(missing());
    }
    let (cloud, _flight) = opened(&plugin, &caller).await?;
    let host = laravel::resolve::<Host>().await?;
    let file = host
        .blobs
        .kept(caller.tenant.as_str(), &plugin, &blob)
        .await
        .map_err(refused)?
        .ok_or_else(missing)?;
    let transfer = cloud
        .transfers
        .acquire(Some(account.user.id), &client_of(address))?;
    let stored = Stored {
        name: &file.name,
        mime: &file.media_type,
        etag: &file.blob,
        size: file.size,
        blob: &file.blob,
        wants_download: presentation == "download",
    };
    Ok(content::respond(&cloud, stored, &method, &headers, transfer).await?)
}

fn uploader<'a>(plugin: &'a str, caller: &'a Caller) -> Result<Uploader<'a>> {
    Uploader::of(plugin, caller).ok_or_else(|| refused(CapabilityError::Denied))
}

pub(super) async fn attached(
    plugin: &str,
    caller: &Caller,
    headers: &HeaderMap,
) -> Result<Vec<PluginBlob>> {
    let Some(value) = headers.get("x-plugin-files") else {
        return Ok(Vec::new());
    };
    let mut seen = HashSet::new();
    let ids: Vec<String> = value
        .to_str()
        .unwrap_or_default()
        .split(',')
        .map(str::to_owned)
        .collect();
    let is_listed =
        ids.len() <= MAX_FILES_PER_VISIT && ids.iter().all(|id| !id.is_empty() && seen.insert(id));
    if !is_listed {
        return Err(Failure::invalid("files", "name up to 20 different files"));
    }
    let host = laravel::resolve::<Host>().await?;
    host.uploads
        .unclaimed(uploader(plugin, caller)?, &ids)
        .await
        .map_err(|error| match error {
            CapabilityError::NotFound => {
                Failure::invalid("files", "a file is not there any more, choose it again")
            }
            other => refused(other),
        })
}

pub(super) fn links(
    plugin: &str,
    caller: &Caller,
    files: &[ShownFile],
) -> Result<std::collections::BTreeMap<String, String>> {
    let Identity::User(viewer) = &caller.identity else {
        return Ok(Default::default());
    };
    files
        .iter()
        .map(|file| {
            let presentation = match file.presentation {
                Presentation::Inline => "inline",
                Presentation::Thumbnail => "thumbnail",
                Presentation::Download => "download",
            };
            let signed = match &file.source {
                Source::Blob(blob) => {
                    let parameters = (plugin, &**viewer, presentation, blob.as_str());
                    laravel::url::temporary_signed_route(show, LINK_MINUTES.minutes(), parameters)?
                }
                Source::File(node) => {
                    let parameters = (plugin, &**viewer, presentation, *node);
                    let handler = plugin_drive::show;
                    laravel::url::temporary_signed_route(
                        handler,
                        LINK_MINUTES.minutes(),
                        parameters,
                    )?
                }
            };
            Ok((file.key.clone(), path_of(&signed)?))
        })
        .collect()
}

pub(super) fn path_of(url: &str) -> Result<String> {
    let after_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let start = after_scheme
        .find('/')
        .ok_or_else(|| Failure::from(laravel::abort(500)))?;
    Ok(after_scheme[start..].to_owned())
}

pub(super) async fn opened(plugin: &str, caller: &Caller) -> Result<(Inject<Cloud>, Flight)> {
    let cloud = laravel::resolve::<Cloud>().await?;
    let runtime = laravel::resolve::<Engine>().await?;
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    flight
        .open_page(plugin, caller)
        .await
        .map_err(runtime_failure)?;
    Ok((cloud, flight))
}

fn media_type(headers: &HeaderMap) -> Result<String> {
    let declared = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let essence = declared.split(';').next().unwrap_or_default().trim();
    if essence.is_empty() {
        return Ok("application/octet-stream".to_owned());
    }
    let is_token = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "!#$&^_.+-".contains(c))
    };
    match essence.split_once('/') {
        Some((kind, subtype)) if is_token(kind) && is_token(subtype) => {
            Ok(essence.to_ascii_lowercase())
        }
        _ => Err(Failure::invalid(
            "files",
            "the type of this file is not readable",
        )),
    }
}

fn file_name(name: &str) -> Result<&str> {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    if name.is_empty() || name.len() > 255 || name.chars().any(char::is_control) {
        return Err(Failure::invalid(
            "files",
            "the name of this file is not usable",
        ));
    }
    Ok(name)
}

fn refused(error: CapabilityError) -> Failure {
    match error {
        CapabilityError::Denied => Failure::from(laravel::abort(403)),
        CapabilityError::NotFound => missing(),
        CapabilityError::Invalid(reason) | CapabilityError::Conflict(reason) => {
            Failure::invalid("files", &reason)
        }
        CapabilityError::Refused(refused) => Failure::invalid("files", &refused.sentence),
        CapabilityError::Limit(reason) => Failure::from(laravel::abort_with(413, reason)),
        CapabilityError::Unavailable => Failure::from(laravel::abort(503)),
    }
}

pub(super) fn missing() -> Failure {
    Failure::from(laravel::abort(404))
}
