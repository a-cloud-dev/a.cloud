use laravel::http::header::{HeaderName, HeaderValue};
use laravel::http::{Next, Request, Response, middleware};
use laravel::view;

use super::page_media::PageMedia;
use crate::config::CallsConfig;

const NONCE_LENGTH: usize = 32;
pub(super) const ASSET_PREFIX: &str = "/build/assets/";
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
const HSTS: &str = "max-age=31536000; includeSubDomains";
pub(super) fn request_target(request: &Request) -> String {
    request
        .uri()
        .path_and_query()
        .map_or_else(|| request.path().to_owned(), ToString::to_string)
}

fn page_policy(nonce: &str, needs_media: bool) -> String {
    let (connect, media) = if needs_media {
        let sources = laravel::config().section::<CallsConfig>().connect_sources();
        (
            format!("'self' {}", sources.join(" ")),
            " media-src 'self' blob: mediastream:;",
        )
    } else {
        ("'self'".to_owned(), "")
    };

    format!(
        "default-src 'self'; script-src 'nonce-{nonce}' 'strict-dynamic'; style-src 'self' 'nonce-{nonce}'; \
         style-src-attr 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; connect-src {connect}; \
         object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none';{media}"
    )
}

#[middleware]
pub async fn csp_headers(mut request: Request, next: Next) -> Response {
    let nonce = laravel::str::random(NONCE_LENGTH);
    view::use_csp_nonce(&nonce);
    let is_https = request.is_secure() || laravel::config().app.url.starts_with("https://");
    let media = PageMedia::default();
    request.extensions_mut().insert(media.clone());

    let mut response = next.run(request).await;
    let needs_media = media.is_needed();
    let policy = page_policy(&nonce, needs_media);
    set_default(&mut response, "content-security-policy", &policy);
    set_default(&mut response, "referrer-policy", "same-origin");
    let devices = if needs_media {
        "camera=(self), microphone=(self), display-capture=(self), geolocation=()"
    } else {
        "camera=(), microphone=(), geolocation=()"
    };
    set_default(&mut response, "permissions-policy", devices);
    set_default(&mut response, "cross-origin-opener-policy", "same-origin");
    if is_https {
        set_default(&mut response, "strict-transport-security", HSTS);
    }
    response
}

#[middleware]
pub async fn cache_build_assets(request: Request, next: Next) -> Response {
    let path = request.path();
    let is_immutable = path.starts_with(ASSET_PREFIX);
    if let Some(response) = super::precompressed::answer(&request).await {
        return response;
    }
    let mut response = next.run(request).await;
    if is_immutable && response.status().is_success() {
        set_default(&mut response, "cache-control", IMMUTABLE);
    }
    response
}

fn set_default(response: &mut Response, name: &'static str, value: &str) {
    let name = HeaderName::from_static(name);
    if response.headers().contains_key(&name) {
        return;
    }
    if let Ok(value) = HeaderValue::from_str(value) {
        response.headers_mut().insert(name, value);
    }
}
