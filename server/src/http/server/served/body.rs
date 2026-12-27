use std::time::Duration;

use acloud_platform::{BlobUpload, Host, Uploader};
use acloud_rights::Error as CapabilityError;
use acloud_runtime::Caller;
use axum::body::{Body, HttpBody};
use axum::http::StatusCode;
use futures_util::StreamExt;
use tokio::time::Instant;

use super::upload::Upload;
use crate::services::component_runtime::Content;

pub(super) type Taken = (Content, Option<Upload>);

const TEXT_BYTES: usize = 4 * 1024 * 1024;
const RAW_BYTES: usize = 64 * 1024;
const MOST_BYTES: u64 = 256 * 1024 * 1024;

const SLOWEST_BYTES: usize = 16 * 1024;
const SLOWEST_WINDOW: Duration = Duration::from_secs(10);

struct Pace {
    due: Instant,
    bytes: usize,
}

impl Pace {
    fn begin() -> Self {
        Self {
            due: Instant::now() + SLOWEST_WINDOW,
            bytes: 0,
        }
    }

    async fn next<S: StreamExt + Unpin>(
        &self,
        stream: &mut S,
    ) -> Result<Option<S::Item>, StatusCode> {
        tokio::time::timeout_at(self.due, stream.next())
            .await
            .map_err(|_| StatusCode::REQUEST_TIMEOUT)
    }

    fn moved(&mut self, bytes: usize) {
        self.bytes += bytes;
        if self.bytes >= SLOWEST_BYTES {
            *self = Self::begin();
        }
    }
}

fn failed(error: CapabilityError) -> StatusCode {
    match error {
        CapabilityError::Limit(_) => StatusCode::PAYLOAD_TOO_LARGE,
        CapabilityError::Invalid(_) => StatusCode::BAD_REQUEST,
        CapabilityError::Denied => StatusCode::FORBIDDEN,
        error => {
            tracing::warn!(%error, "cannot take the body of a served request");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

fn inline(bytes: Vec<u8>) -> Result<Content, Vec<u8>> {
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Content::Text(text)),
        Err(raw) if raw.as_bytes().len() <= RAW_BYTES => Ok(Content::Bytes(raw.into_bytes())),
        Err(raw) => Err(raw.into_bytes()),
    }
}

pub(super) async fn take(
    body: Body,
    media_type: &str,
    plugin: &str,
    (host, caller): (&Host, &Caller),
) -> Result<Taken, StatusCode> {
    if body.size_hint().lower() > MOST_BYTES {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let mut stream = body.into_data_stream();
    let mut held = Vec::new();
    let mut upload: Option<BlobUpload> = None;
    let mut size = 0_u64;
    let mut pace = Pace::begin();
    while let Some(chunk) = pace.next(&mut stream).await? {
        let chunk = chunk.map_err(|_| StatusCode::BAD_REQUEST)?;
        pace.moved(chunk.len());
        size = size.saturating_add(chunk.len() as u64);
        if size > MOST_BYTES {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        match &mut upload {
            Some(upload) => upload.write(&chunk).await.map_err(failed)?,
            None if held.len() + chunk.len() > TEXT_BYTES => {
                let mut started = start(host, plugin, caller, media_type).await?;
                started.write(&held).await.map_err(failed)?;
                started.write(&chunk).await.map_err(failed)?;
                held = Vec::new();
                upload = Some(started);
            }
            None => held.extend_from_slice(&chunk),
        }
    }
    let upload = match upload {
        Some(upload) => upload,
        None => match inline(held) {
            Ok(content) => return Ok((content, None)),
            Err(raw) => {
                let mut started = start(host, plugin, caller, media_type).await?;
                started.write(&raw).await.map_err(failed)?;
                started
            }
        },
    };
    accept(host.clone(), plugin.to_owned(), caller.clone(), upload).await
}

async fn accept(
    host: Host,
    plugin: String,
    caller: Caller,
    upload: BlobUpload,
) -> Result<Taken, StatusCode> {
    let accepting = tokio::spawn(async move {
        let by = uploader(&plugin, &caller)?;
        let blob = host.uploads.accept(by, upload).await?;
        let held = Upload::held(&host, &plugin, &caller, &blob.id);
        Ok((Content::Blob(blob), Some(held)))
    });
    accepting
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map_err(failed)
}

pub(super) fn uploader<'a>(
    plugin: &'a str,
    caller: &'a Caller,
) -> Result<Uploader<'a>, CapabilityError> {
    Uploader::of(plugin, caller).ok_or(CapabilityError::Denied)
}

async fn start(
    host: &Host,
    plugin: &str,
    caller: &Caller,
    media_type: &str,
) -> Result<BlobUpload, StatusCode> {
    let by = uploader(plugin, caller).map_err(failed)?;
    let started = host.uploads.start(by, "body", media_type);
    started.await.map_err(failed)
}
