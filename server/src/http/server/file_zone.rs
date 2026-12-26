use std::sync::Arc;

use acloud_core::Cloud;
use acloud_core::access::ClientAddress;
use acloud_core::access::{AccessDecision, FilesClosed, Origin, ZoneSnapshot, files_decision};
use acloud_nextcloud::Ocs;
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use percent_encoding::percent_decode_str;

use crate::http::failure::BUSY_SECONDS;
use crate::http::middleware::zone::zone_restricted_response;

const FILES: &str = "files";

#[derive(Clone)]
pub struct FileZone {
    pub cloud: Cloud,
    pub fixed_zone: Option<String>,
    pub zone_header: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Door {
    Page { is_ocs: bool },
    Protocol,
}

pub fn gives_files(path: &str) -> bool {
    matches!(door(path), Some(Door::Page { .. }))
}

fn door(path: &str) -> Option<Door> {
    let decoded = percent_decode_str(path).decode_utf8_lossy();
    let mut segments: Vec<&str> = decoded.split('/').filter(|part| !part.is_empty()).collect();
    if segments.first() == Some(&"index.php") {
        segments.remove(0);
    }
    let is_ocs = matches!(segments.as_slice(), ["ocs", "v1.php" | "v2.php", ..]);
    if is_ocs {
        segments.drain(..2);
    }
    match segments.as_slice() {
        ["remote.php" | "mcp", ..] => Some(Door::Protocol),
        ["files" | "versions" | "s" | "shares" | "share-targets", ..]
        | ["account", "export.zip" | "app-files", ..]
        | ["apps", "files_sharing" | "groupfolders", ..]
        | ["apps", _, "files" | "drive" | "uploads" | "choices", ..]
        | ["apps", _, "live", "file", ..]
        | ["core", "preview" | "preview.png"] => Some(Door::Page { is_ocs }),
        _ => None,
    }
}

pub async fn keep_files_in_their_zone(
    State(zone): State<FileZone>,
    mut request: Request,
    next: Next,
) -> Response {
    let Some(door) = door(request.uri().path()) else {
        return next.run(request).await;
    };
    let snapshot = match snapshot_unless_closed(&zone.cloud, request.uri().path()).await {
        Ok(Some(snapshot)) => snapshot,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(error) => {
            tracing::error!(%error, "the network zones could not be read");
            let retry = [(header::RETRY_AFTER, BUSY_SECONDS)];
            return (StatusCode::SERVICE_UNAVAILABLE, retry).into_response();
        }
    };
    let origin = Origin {
        fixed_zone: zone.fixed_zone.clone(),
        proxy_header: zone
            .zone_header
            .as_deref()
            .and_then(|name| request.headers().get(name)?.to_str().ok())
            .map(str::to_owned),
        address: request
            .extensions()
            .get::<ClientAddress>()
            .and_then(|client| client.0.parse().ok()),
    };
    let decision = files_decision(&snapshot, &origin.trust(&snapshot));
    let Some((required_zone, zone_label)) = refused_from(&decision) else {
        return next.run(request).await;
    };
    match door {
        Door::Protocol => {
            request.extensions_mut().insert(FilesClosed);
            next.run(request).await
        }
        Door::Page { is_ocs: true } => {
            let accept = request
                .headers()
                .get(header::ACCEPT)
                .and_then(|value| value.to_str().ok());
            Ocs::from_request(request.uri().path(), request.uri().query(), accept)
                .failure(
                    StatusCode::FORBIDDEN.as_u16(),
                    "Not allowed from this network",
                )
                .into_http()
        }
        Door::Page { is_ocs: false } => {
            zone_restricted_response(FILES, required_zone, zone_label).into_http()
        }
    }
}

async fn snapshot_unless_closed(
    cloud: &Cloud,
    path: &str,
) -> acloud_base::Result<Option<Arc<ZoneSnapshot>>> {
    if acloud_nextcloud::is_closed(cloud, path).await? {
        return Ok(None);
    }
    cloud.access.snapshot().await.map(Some)
}

fn refused_from(decision: &AccessDecision) -> Option<(String, String)> {
    decision
        .restriction()
        .map(|(required_zone, zone_label, _)| (required_zone.to_owned(), zone_label.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_file_door_however_it_is_written() {
        for path in [
            "/files",
            "//files/7/content",
            "/%66iles/7/content",
            "/index.php/core/preview.png",
            "/s/token/files/1/content",
            "/apps/notes/files/a/b/c",
            "/apps/notes/live/file/7/join",
            "/apps/notes/live/%66ile/7/ops",
        ] {
            assert!(gives_files(path), "{path}");
        }
        assert_eq!(
            door("/index.php/ocs/v1.php/apps/files_sharing/api/v1/shares"),
            Some(Door::Page { is_ocs: true })
        );
        assert_eq!(door("/remote.php/dav/files/ada/"), Some(Door::Protocol));
        assert_eq!(door("/mcp"), Some(Door::Protocol));
        assert_eq!(door("/filesystem"), None);
        assert_eq!(door("/apps/notes/live/page/7/join"), None);
        assert_eq!(door("/ocs/v2.php/cloud/user"), None);
    }
}
