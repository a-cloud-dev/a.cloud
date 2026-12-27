use acloud_core::Cloud;
use acloud_files::blobs::ReadShare;
use acloud_platform::Host;
use acloud_runtime::{Caller, Identity};
use axum::body::Body;
use axum::http::StatusCode;

use crate::services::component_runtime::Answer;

pub(crate) async fn body(
    cloud: &Cloud,
    (host, caller): (&Host, &Caller),
    plugin: &str,
    answer: Answer,
) -> Result<(Body, Option<String>), StatusCode> {
    let id = match answer {
        Answer::Bytes(bytes) => return Ok((Body::from(bytes), None)),
        Answer::Made(lent) => {
            let stream = stored(cloud, share_for(cloud, caller), &lent.content, lent.size).await?;
            return Ok((stream, Some(lent.media_type)));
        }
        Answer::Blob(id) => id,
    };
    let file = host
        .blobs
        .kept(caller.tenant.as_str(), plugin, &id)
        .await
        .map_err(|error| unexpected(&error))?
        .ok_or_else(|| unnamed(plugin))?;
    let size = u64::try_from(file.size).unwrap_or_default();
    let stream = stored(cloud, share_for(cloud, caller), &file.blob, size).await?;
    Ok((stream, Some(file.media_type)))
}

fn share_for(cloud: &Cloud, caller: &Caller) -> ReadShare {
    let person = match &caller.identity {
        Identity::User(user) => user.parse().ok(),
        Identity::Service(_) => None,
    };
    cloud.transfers.share(person, "")
}

async fn stored(
    cloud: &Cloud,
    share: ReadShare,
    content: &str,
    size: u64,
) -> Result<Body, StatusCode> {
    let stream = cloud
        .blobs
        .read_for(share, content, 0..size)
        .await
        .map_err(|error| unexpected(&error))?;
    Ok(Body::from_stream(stream))
}

pub(crate) fn unexpected(error: &dyn std::fmt::Display) -> StatusCode {
    tracing::warn!(%error, "cannot answer a served request");
    StatusCode::INTERNAL_SERVER_ERROR
}

fn unnamed(plugin: &str) -> StatusCode {
    tracing::warn!(
        target: "acloud::plugin",
        plugin,
        "an answer may name only a blob made in this call, or one the app keeps"
    );
    StatusCode::BAD_GATEWAY
}
