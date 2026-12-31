use std::sync::Arc;

use acloud_core::Cloud;
use acloud_nextcloud::Ocs;
use acloud_rights::zones::{
    AccessDecision, ClientAddress, FilesClosed, Origin, TrustContext, ZoneSnapshot, files_decision,
};
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use laravel::Application;
use percent_encoding::percent_decode_str;

use crate::config::ClusterConfig;
use crate::http::failure::BUSY_SECONDS;
use crate::http::middleware::zone::zone_restricted_response;

const FILES: &str = "files";

#[derive(Clone)]
pub struct FileZone {
    cloud: Cloud,
    fixed_zone: Option<String>,
    zone_header: Option<String>,
}

impl FileZone {
    pub fn of(app: &Application, cloud: &Cloud) -> Self {
        let cluster = app.config().section::<ClusterConfig>();
        Self {
            cloud: cloud.clone(),
            fixed_zone: cluster.effective_zone(),
            zone_header: cluster
                .trust_zone_header
                .then(|| cluster.zone_header.clone()),
        }
    }

    fn origin(&self, request: &Request) -> Origin {
        Origin {
            fixed_zone: self.fixed_zone.clone(),
            proxy_header: self
                .zone_header
                .as_deref()
                .and_then(|name| request.headers().get(name)?.to_str().ok())
                .map(str::to_owned),
            address: request
                .extensions()
                .get::<ClientAddress>()
                .and_then(|client| client.0.parse().ok()),
        }
    }

    async fn trust(&self, origin: &Origin) -> Result<(Arc<ZoneSnapshot>, TrustContext), Response> {
        match self.cloud.access.snapshot().await {
            Ok(snapshot) => {
                let trust = origin.trust(&snapshot);
                Ok((snapshot, trust))
            }
            Err(error) => Err(busy(&error)),
        }
    }
}

pub async fn tell_the_zone(
    State(zone): State<FileZone>,
    mut request: Request,
    next: Next,
) -> Response {
    let origin = zone.origin(&request);
    match zone.trust(&origin).await {
        Ok((_, trust)) => {
            request.extensions_mut().insert(trust);
            next.run(request).await
        }
        Err(busy) => busy,
    }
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
        [
            "files" | "versions" | "s" | "shares" | "share-rules" | "share-targets",
            ..,
        ]
        | ["account", "export.zip" | "app-files", ..]
        | ["apps", "files_sharing" | "groupfolders", ..]
        | ["apps", _, "files" | "drive" | "uploads" | "choices", ..]
        | ["apps", _, "live", "file", ..]
        | ["core", "preview" | "preview.png"] => Some(Door::Page { is_ocs }),
        ["search", "providers", ..] if is_ocs => Some(Door::Page { is_ocs }),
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
    match acloud_nextcloud::is_closed(&zone.cloud, request.uri().path()).await {
        Ok(false) => {}
        Ok(true) => return StatusCode::NOT_FOUND.into_response(),
        Err(error) => return busy(&error),
    }
    let origin = zone.origin(&request);
    let (snapshot, trust) = match zone.trust(&origin).await {
        Ok(found) => found,
        Err(busy) => return busy,
    };
    let decision = files_decision(&snapshot, &trust);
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

fn busy(error: &acloud_base::Error) -> Response {
    tracing::error!(%error, "the network zones could not be read");
    let retry = [(header::RETRY_AFTER, BUSY_SECONDS)];
    (StatusCode::SERVICE_UNAVAILABLE, retry).into_response()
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
