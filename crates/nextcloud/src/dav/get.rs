use acloud_core::transfers::guarded;
use acloud_files::Entry;
use acloud_files::delivery::{Span, matches_any, span, unquote};
use axum::body::Body;
use axum::http::header::{
    ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, IF_MATCH,
    IF_MODIFIED_SINCE, IF_NONE_MATCH, IF_RANGE, LAST_MODIFIED, RANGE,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;

use crate::dav::date::{http_date, parse_http_date};
use crate::dav::error::DavError;
use crate::dav::headers::{
    add_download_security, add_entry_headers, content_disposition, plain, value,
};
use crate::dav::resolve::entry_at;
use crate::dav::state::Call;

const OC_CHECKSUM: axum::http::HeaderName = axum::http::HeaderName::from_static("oc-checksum");
const DIRECTORY_NOTICE: &str = "This is the WebDAV interface. It can only be accessed by WebDAV clients such as the a.cloud sync client.";

fn text(headers: &HeaderMap, name: axum::http::HeaderName) -> Option<&str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn decide_span(headers: &HeaderMap, entry: &Entry) -> Result<Span, DavError> {
    let size = u64::try_from(entry.node.size).unwrap_or(0);
    let Some(wanted) = text(headers, RANGE) else {
        return Ok(Span::Whole);
    };
    if let Some(guard) = text(headers, IF_RANGE) {
        let guard = guard.trim();
        let holds = if guard.starts_with('"') || guard.starts_with("W/") {
            unquote(guard) == entry.node.etag
        } else {
            parse_http_date(guard).is_some_and(|date| date == entry.node.mtime)
        };
        if !holds {
            return Ok(Span::Whole);
        }
    }
    match span(wanted, size) {
        Span::Unsatisfiable => Err(DavError::unsatisfiable(size)),
        part => Ok(part),
    }
}

fn is_not_modified(headers: &HeaderMap, entry: &Entry) -> bool {
    if let Some(candidates) = text(headers, IF_NONE_MATCH) {
        return matches_any(candidates, &entry.node.etag);
    }
    text(headers, IF_MODIFIED_SINCE)
        .and_then(parse_http_date)
        .is_some_and(|since| entry.node.mtime <= since)
}

fn base_headers(entry: &Entry, instance: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    add_entry_headers(&mut headers, entry, instance);
    headers.insert(LAST_MODIFIED, value(&http_date(entry.node.mtime)));
    headers
}

async fn open_at(call: &Call, hash: &str, start: u64, length: u64) -> Result<Body, DavError> {
    let transfer = call.transfer()?;
    let stream = call
        .cloud()
        .blobs
        .read_for(transfer.share(), hash, start..start.saturating_add(length))
        .await
        .map_err(|error| {
            tracing::error!(%hash, %error, "a stored blob could not be opened");
            DavError::internal(&error)
        })?;

    Ok(Body::from_stream(guarded(stream, transfer)))
}

pub(crate) async fn serve(call: &Call, entry: Entry, is_head: bool) -> Result<Response, DavError> {
    let instance = call.dav.instance().await?;
    let headers = call.headers();
    if entry.node.is_dir {
        let mut response = Response::new(Body::from(if is_head { "" } else { DIRECTORY_NOTICE }));
        response.headers_mut().insert(
            CONTENT_TYPE,
            HeaderValue::from_static("text/plain; charset=utf-8"),
        );
        return Ok(response);
    }
    let hash = entry.node.content()?;
    if let Some(wanted) = text(headers, IF_MATCH)
        && !matches_any(wanted, &entry.node.etag)
    {
        return Err(DavError::precondition_failed(
            "The If-Match precondition failed",
        ));
    }
    let mut response_headers = base_headers(&entry, instance);
    if is_not_modified(headers, &entry) {
        let mut response = plain(StatusCode::NOT_MODIFIED);
        *response.headers_mut() = response_headers;
        return Ok(response);
    }
    let size = u64::try_from(entry.node.size).unwrap_or(0);
    let (status, start, length) = match decide_span(headers, &entry)? {
        Span::Part { start, end } => {
            response_headers.insert(CONTENT_RANGE, value(&format!("bytes {start}-{end}/{size}")));
            (StatusCode::PARTIAL_CONTENT, start, end - start + 1)
        }
        _ => (StatusCode::OK, 0, size),
    };
    let mime = HeaderValue::from_str(&entry.node.mime)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    response_headers.insert(CONTENT_TYPE, mime);
    response_headers.insert(CONTENT_LENGTH, value(&length.to_string()));
    response_headers.insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    response_headers.insert(
        CONTENT_DISPOSITION,
        value(&content_disposition(&entry.node.name)),
    );
    add_download_security(&mut response_headers);
    if let Some(checksum) = &entry.node.checksum {
        response_headers.insert(OC_CHECKSUM, value(checksum));
    }
    let body = if is_head {
        Body::empty()
    } else {
        open_at(call, hash, start, length).await?
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    *response.headers_mut() = response_headers;
    Ok(response)
}

pub(crate) async fn handle(call: Call, is_head: bool) -> Result<Response, DavError> {
    let entry = entry_at(&call, &call.route.segments).await?;
    serve(&call, entry, is_head).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn if_none_match_wins_over_if_modified_since() {
        let entry = acloud_files::testing::sample(false, 31);
        let mut headers = HeaderMap::new();
        headers.insert(IF_NONE_MATCH, HeaderValue::from_static("\"other\""));
        headers.insert(
            IF_MODIFIED_SINCE,
            HeaderValue::from_static("Fri, 01 Jan 2100 00:00:00 GMT"),
        );
        assert!(!is_not_modified(&headers, &entry));
        headers.insert(IF_NONE_MATCH, HeaderValue::from_static("\"abc\""));
        assert!(is_not_modified(&headers, &entry));
    }

    #[test]
    fn if_modified_since_compares_whole_seconds() {
        let entry = acloud_files::testing::sample(false, 31);
        let mut headers = HeaderMap::new();
        headers.insert(IF_MODIFIED_SINCE, value(&http_date(entry.node.mtime)));
        assert!(is_not_modified(&headers, &entry));
        headers.insert(IF_MODIFIED_SINCE, value(&http_date(entry.node.mtime - 1)));
        assert!(!is_not_modified(&headers, &entry));
    }

    #[test]
    fn if_range_with_a_stale_tag_ignores_the_range() {
        let entry = acloud_files::testing::sample(false, 31);
        let mut headers = HeaderMap::new();
        headers.insert(RANGE, HeaderValue::from_static("bytes=0-3"));
        assert_eq!(
            decide_span(&headers, &entry).unwrap(),
            Span::Part { start: 0, end: 3 }
        );
        headers.insert(IF_RANGE, HeaderValue::from_static("\"stale\""));
        assert_eq!(decide_span(&headers, &entry).unwrap(), Span::Whole);
        headers.insert(IF_RANGE, HeaderValue::from_static("\"abc\""));
        assert_eq!(
            decide_span(&headers, &entry).unwrap(),
            Span::Part { start: 0, end: 3 }
        );
    }

    #[test]
    fn unsatisfiable_range_is_an_error() {
        let entry = acloud_files::testing::sample(false, 31);
        let mut headers = HeaderMap::new();
        headers.insert(RANGE, HeaderValue::from_static("bytes=500-"));
        assert!(decide_span(&headers, &entry).is_err());
    }
}
