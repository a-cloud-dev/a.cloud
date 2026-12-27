use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::transfers::{TransferGuard, guarded};
use acloud_files::delivery::{Span, matches_any, shown, span, unquote};
use axum::body::Body;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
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

    if is_known(headers, stored.etag) {
        return build(builder.status(StatusCode::NOT_MODIFIED), Body::empty());
    }
    let span = choose_span(headers, stored.etag, size);
    let shown = shown(stored.mime, stored.wants_download);
    let builder = builder
        .header(header::CONTENT_TYPE, shown.mime)
        .header(
            header::CONTENT_DISPOSITION,
            disposition(stored.name, shown.is_inline),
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
            .blobs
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

fn sent(headers: &HeaderMap, name: HeaderName) -> Option<&str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

pub(crate) fn is_known(headers: &HeaderMap, etag: &str) -> bool {
    sent(headers, header::IF_NONE_MATCH).is_some_and(|tags| matches_any(tags, etag))
}

pub(crate) fn choose_span(headers: &HeaderMap, etag: &str, size: u64) -> Span {
    let is_stale = sent(headers, header::IF_RANGE).is_some_and(|tag| unquote(tag) != etag);
    match sent(headers, header::RANGE) {
        Some(range) if !is_stale => span(range, size),
        _ => Span::Whole,
    }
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
