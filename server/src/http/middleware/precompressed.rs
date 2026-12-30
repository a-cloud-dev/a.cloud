use acloud_core::Cloud;
use axum::body::Body;
use laravel::http::header::{self, HeaderValue};
use laravel::http::{Method, Request, Response, StatusCode};
use tokio_util::io::ReaderStream;

use super::csp::ASSET_PREFIX;

const IMMUTABLE: &str = "public, max-age=31536000, immutable";

const TYPES: [(&str, &str); 6] = [
    (".js", "text/javascript"),
    (".css", "text/css"),
    (".svg", "image/svg+xml"),
    (".json", "application/json"),
    (".wasm", "application/wasm"),
    (".woff2", "font/woff2"),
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

fn page_file(request: &Request) -> Option<(&str, &'static str)> {
    let name = request.path().strip_prefix(ASSET_PREFIX)?;
    if request.method() != Method::GET || !is_plain_name(name) {
        return None;
    }
    let (_, content_type) = TYPES.iter().find(|(suffix, _)| name.ends_with(suffix))?;
    Some((name, content_type))
}

pub async fn answer(request: &Request) -> Option<Response> {
    let (name, content_type) = page_file(request)?;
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
        let body = Body::from_stream(ReaderStream::new(file));

        return Some(kept_for_good(body, length, content_type, Some(coding)));
    }

    None
}

fn kept_for_good(
    body: Body,
    length: u64,
    content_type: &'static str,
    coding: Option<&'static str>,
) -> Response {
    let mut response = Response::new((StatusCode::OK, body));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    if let Some(coding) = coding {
        headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static(coding));
    }
    headers.insert(header::VARY, HeaderValue::from_static("accept-encoding"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(IMMUTABLE));
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

pub struct Wanted {
    name: String,
    content_type: &'static str,
    takes_gzip: bool,
}

impl Wanted {
    pub fn by(request: &Request) -> Option<Self> {
        let (name, content_type) = page_file(request)?;
        Some(Self {
            name: name.to_owned(),
            content_type,
            takes_gzip: accepted(request, "gzip"),
        })
    }

    pub async fn of_another_version(&self) -> Option<Response> {
        let cloud = laravel::resolve::<Cloud>().await.ok()?;
        let mut forms = vec![self.name.clone()];
        if self.takes_gzip {
            forms.insert(0, format!("{}.gz", self.name));
        }
        let found = cloud.page_files.first_of(&forms).await;
        let (form, content) = found
            .inspect_err(|error| tracing::warn!(%error, "cannot look for a page file"))
            .ok()??;
        let coding = (form != self.name).then_some("gzip");
        let length = content.len() as u64;
        let body = Body::from(content);
        Some(kept_for_good(body, length, self.content_type, coding))
    }
}
