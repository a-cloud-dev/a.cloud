use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::transfers::{TransferGuard, guarded};
use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};

const FILENAME_ESCAPES: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'%')
    .add(b'\'')
    .add(b'(')
    .add(b')')
    .add(b',')
    .add(b';')
    .add(b'\\')
    .add(b'/');
const SANDBOX_POLICY: &str = "sandbox; default-src 'none'; frame-ancestors 'self'";

pub struct Stored<'a> {
    pub name: &'a str,
    pub mime: &'a str,
    pub etag: &'a str,
    pub size: i64,
    pub blob: &'a str,
    pub wants_download: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Span {
    Whole,
    Part { start: u64, end: u64 },
    Unsatisfiable,
}

pub async fn respond(
    cloud: &Cloud,
    stored: Stored<'_>,
    method: &Method,
    headers: &HeaderMap,
    transfer: TransferGuard,
) -> Result<Response, Error> {
    let size = u64::try_from(stored.size).unwrap_or(0);
    let quoted = format!("\"{}\"", stored.etag);
    let builder = Response::builder()
        .header(header::ETAG, &quoted)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "private, no-cache")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");

    if matches_etag(headers, &quoted) {
        return build(builder.status(StatusCode::NOT_MODIFIED), Body::empty());
    }
    let span = choose_span(headers, &quoted, size);
    let (mime, is_inline) = presentation(stored.mime, stored.wants_download);
    let builder = builder
        .header(header::CONTENT_TYPE, mime)
        .header(
            header::CONTENT_DISPOSITION,
            disposition(stored.name, is_inline),
        )
        .header(header::CONTENT_SECURITY_POLICY, SANDBOX_POLICY);

    let (status, start, length, builder) = match span {
        Span::Whole => (StatusCode::OK, 0, size, builder),
        Span::Part { start, end } => (
            StatusCode::PARTIAL_CONTENT,
            start,
            end - start + 1,
            builder.header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}")),
        ),
        Span::Unsatisfiable => {
            let builder = builder
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{size}"));
            return build(builder, Body::empty());
        }
    };
    let builder = builder
        .status(status)
        .header(header::CONTENT_LENGTH, length);
    if method == Method::HEAD || length == 0 {
        return build(builder, Body::empty());
    }
    let stream = guarded(
        cloud
            .files
            .blobs()
            .read_for(
                transfer.share(),
                stored.blob,
                start..start.saturating_add(length),
            )
            .await?,
        transfer,
    );

    build(builder, Body::from_stream(stream))
}

fn build(builder: axum::http::response::Builder, body: Body) -> Result<Response, Error> {
    builder
        .body(body)
        .map_err(|error| Error::Io(std::io::Error::other(error)))
}

fn matches_etag(headers: &HeaderMap, quoted: &str) -> bool {
    headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value
                .split(',')
                .map(|tag| tag.trim().trim_start_matches("W/"))
                .any(|tag| tag == "*" || tag == quoted)
        })
}

pub(crate) fn choose_span(headers: &HeaderMap, quoted: &str, size: u64) -> Span {
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok());
    let is_stale = headers
        .get(header::IF_RANGE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|condition| condition != quoted);
    match range {
        Some(range) if !is_stale => parse_range(range, size),
        _ => Span::Whole,
    }
}

fn parse_range(header: &str, size: u64) -> Span {
    let Some(spec) = header.trim().strip_prefix("bytes=") else {
        return Span::Whole;
    };
    if spec.contains(',') {
        return Span::Whole;
    }
    let Some((first, last)) = spec.split_once('-') else {
        return Span::Whole;
    };
    let (first, last) = (first.trim(), last.trim());
    let bounds = match (first.is_empty(), last.is_empty()) {
        (true, false) => last
            .parse::<u64>()
            .ok()
            .filter(|suffix| *suffix > 0)
            .map(|suffix| (size.saturating_sub(suffix), size.saturating_sub(1))),
        (false, true) => first
            .parse::<u64>()
            .ok()
            .map(|start| (start, size.saturating_sub(1))),
        (false, false) => first
            .parse::<u64>()
            .ok()
            .zip(last.parse::<u64>().ok())
            .map(|(start, end)| (start, end.min(size.saturating_sub(1)))),
        (true, true) => None,
    };
    match bounds {
        Some((start, end)) if size > 0 && start <= end && start < size => Span::Part { start, end },
        Some(_) => Span::Unsatisfiable,
        None => Span::Whole,
    }
}

fn presentation(mime: &str, wants_download: bool) -> (HeaderValue, bool) {
    let essence = mime
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let is_safe = !wants_download
        && match essence.as_str() {
            "image/svg+xml" => false,
            "application/pdf" => true,
            other => ["image/", "audio/", "video/", "text/"]
                .iter()
                .any(|prefix| other.starts_with(prefix)),
        };
    if !is_safe {
        return (HeaderValue::from_static("application/octet-stream"), false);
    }
    if essence.starts_with("text/") {
        return (HeaderValue::from_static("text/plain; charset=utf-8"), true);
    }
    let value = HeaderValue::from_str(&essence)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));

    (value, true)
}

pub fn disposition(name: &str, is_inline: bool) -> HeaderValue {
    let kind = if is_inline { "inline" } else { "attachment" };
    let fallback: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_graphic() && !"\"\\%;".contains(character) || character == ' ' {
                character
            } else {
                '_'
            }
        })
        .collect();
    let encoded = utf8_percent_encode(name, FILENAME_ESCAPES);
    let value = format!("{kind}; filename=\"{fallback}\"; filename*=UTF-8''{encoded}");

    HeaderValue::from_str(&value).unwrap_or_else(|_| HeaderValue::from_static("attachment"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_three_range_forms() {
        assert_eq!(
            parse_range("bytes=0-9", 100),
            Span::Part { start: 0, end: 9 }
        );
        assert_eq!(
            parse_range("bytes=90-", 100),
            Span::Part { start: 90, end: 99 }
        );
        assert_eq!(
            parse_range("bytes=-10", 100),
            Span::Part { start: 90, end: 99 }
        );
    }

    #[test]
    fn rejects_ranges_past_the_end_and_ignores_multiple_ranges() {
        assert_eq!(parse_range("bytes=200-300", 100), Span::Unsatisfiable);
        assert_eq!(parse_range("bytes=0-1,5-6", 100), Span::Whole);
    }

    #[test]
    fn only_safe_types_are_inline() {
        assert!(presentation("image/png", false).1);
        assert!(presentation("application/pdf", false).1);
        assert!(!presentation("image/svg+xml", false).1);
        assert!(!presentation("text/html", true).1);
        assert_eq!(
            presentation("text/html", false).0,
            "text/plain; charset=utf-8"
        );
        assert!(!presentation("application/x-msdownload", false).1);
    }
}
