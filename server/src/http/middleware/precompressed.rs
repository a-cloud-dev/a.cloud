use axum::body::Body;
use laravel::http::header::{self, HeaderValue};
use laravel::http::{Method, Request, Response, StatusCode};
use tokio_util::io::ReaderStream;

use super::csp::ASSET_PREFIX;

const IMMUTABLE: &str = "public, max-age=31536000, immutable";

const TYPES: [(&str, &str); 4] = [
    (".js", "text/javascript"),
    (".css", "text/css"),
    (".svg", "image/svg+xml"),
    (".json", "application/json"),
];

fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

pub fn accepted(request: &Request, coding: &str) -> bool {
    request.header("accept-encoding").is_some_and(|value| {
        value.split(',').any(|part| {
            part.split(';')
                .next()
                .is_some_and(|name| name.trim() == coding)
        })
    })
}

pub async fn answer(request: &Request) -> Option<Response> {
    let name = request.path().strip_prefix(ASSET_PREFIX)?;
    if request.method() != Method::GET || !is_plain_name(name) {
        return None;
    }
    let (_, content_type) = TYPES.iter().find(|(suffix, _)| name.ends_with(suffix))?;
    for (coding, suffix) in [("br", ".br"), ("gzip", ".gz")] {
        if !accepted(request, coding) {
            continue;
        }
        let path = laravel::config()
            .app
            .public_path(format!("build/assets/{name}{suffix}"));
        let Ok(file) = tokio::fs::File::open(&path).await else {
            continue;
        };
        let length = file.metadata().await.ok()?.len();
        let mut response =
            Response::new((StatusCode::OK, Body::from_stream(ReaderStream::new(file))));
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
        headers.insert(
            header::CONTENT_ENCODING,
            HeaderValue::from_static(if coding == "br" { "br" } else { "gzip" }),
        );
        headers.insert(header::VARY, HeaderValue::from_static("accept-encoding"));
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(IMMUTABLE));
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
        headers.insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );

        return Some(response);
    }

    None
}
