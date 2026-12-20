use laravel::http::header::{HeaderName, HeaderValue};
use laravel::http::{Method, Next, Request, Response, StatusCode, middleware};
use laravel::view;

use crate::config::CallsConfig;

const NONCE_LENGTH: usize = 32;
pub(super) const ASSET_PREFIX: &str = "/build/assets/";
const PDF_OCR_PREFIX: &str = "/ocr/pdf/6.0.1/";
const FONTS_PREFIX: &str = "/engine-fonts/";
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
const HSTS: &str = "max-age=31536000; includeSubDomains";
const OFFICE_PAGE_PREFIX: &str = "/office/";
const WORKER_POLICY: &str =
    "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'";
const MEET_PAGE_PREFIX: &str = "/meet/";
const INERTIA_LOCATION: &str = "x-inertia-location";

fn is_office_page(path: &str) -> bool {
    path.strip_prefix(OFFICE_PAGE_PREFIX)
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()))
}

fn is_meet_page(path: &str) -> bool {
    path.strip_prefix(MEET_PAGE_PREFIX)
        .is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))
}

fn referer_path(referer: &str) -> &str {
    let after_scheme = referer.split_once("://").map_or(referer, |(_, rest)| rest);
    let path = after_scheme.find('/').map_or("/", |at| &after_scheme[at..]);

    path.split(['?', '#']).next().unwrap_or("/")
}

fn needs_full_load(request: &Request) -> bool {
    if request.method() != Method::GET || request.header("x-inertia").is_none() {
        return false;
    }
    let from = request
        .header("referer")
        .map_or(PageKind::Plain, |referer| page_kind(referer_path(referer)));

    from != page_kind(request.path())
}

#[derive(PartialEq, Eq)]
enum PageKind {
    Plain,
    Tex,
    Office,
    Meet,
}

fn page_kind(path: &str) -> PageKind {
    if path
        .strip_prefix("/files/")
        .and_then(|rest| rest.strip_suffix("/edit/tex"))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
    {
        PageKind::Tex
    } else if is_office_page(path) {
        PageKind::Office
    } else if is_meet_page(path) {
        PageKind::Meet
    } else {
        PageKind::Plain
    }
}

fn full_load(request: &Request) -> Response {
    let target = request
        .uri()
        .path_and_query()
        .map_or_else(|| request.path().to_owned(), ToString::to_string);
    let mut response = Response::new((StatusCode::CONFLICT, ""));
    if let Ok(value) = HeaderValue::from_str(&target) {
        response
            .headers_mut()
            .insert(HeaderName::from_static(INERTIA_LOCATION), value);
    }

    response
}

fn page_policy(nonce: &str, path: &str) -> String {
    let (eval, worker) = if is_office_page(path) {
        (" 'wasm-unsafe-eval'", " worker-src 'self';")
    } else {
        ("", "")
    };

    let (connect, media) = if is_meet_page(path) {
        let sources = laravel::config().section::<CallsConfig>().connect_sources();
        (
            format!("'self' {}", sources.join(" ")),
            " media-src 'self' blob: mediastream:;",
        )
    } else {
        ("'self'".to_owned(), "")
    };

    let overleaf = if page_kind(path) == PageKind::Tex {
        " https://www.overleaf.com/docs"
    } else {
        ""
    };

    format!(
        "default-src 'self'; script-src 'nonce-{nonce}' 'strict-dynamic'{eval}; style-src 'self' 'nonce-{nonce}'; \
         style-src-attr 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; connect-src {connect}; \
         object-src 'none'; base-uri 'self'; form-action 'self'{overleaf}; frame-ancestors 'none';{worker}{media}"
    )
}

fn is_script_asset(path: &str) -> bool {
    (path.starts_with(ASSET_PREFIX) && path.ends_with(".js"))
        || matches!(
            path.strip_prefix(PDF_OCR_PREFIX),
            Some("worker.min.js" | "tesseract-core-lstm.wasm.js")
        )
}

fn is_wasm_asset(path: &str) -> bool {
    (path.starts_with(ASSET_PREFIX) && path.ends_with(".wasm"))
        || path.strip_prefix(PDF_OCR_PREFIX) == Some("tesseract-core-lstm.wasm")
}

#[middleware]
pub async fn csp_headers(request: Request, next: Next) -> Response {
    if needs_full_load(&request) {
        return full_load(&request);
    }
    let nonce = laravel::str::random(NONCE_LENGTH);
    view::use_csp_nonce(&nonce);
    let is_https = request.is_secure() || laravel::config().app.url.starts_with("https://");
    let path = request.path().to_owned();

    let mut response = next.run(request).await;
    let policy = if is_script_asset(&path) {
        WORKER_POLICY.to_owned()
    } else {
        page_policy(&nonce, &path)
    };
    set_default(&mut response, "content-security-policy", &policy);
    if is_wasm_asset(&path) && response.status().is_success() {
        replace(&mut response, "content-type", "application/wasm");
    }
    set_default(&mut response, "referrer-policy", "same-origin");
    let devices = if is_meet_page(&path) {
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
    let is_immutable = path.starts_with(ASSET_PREFIX)
        || path.starts_with(PDF_OCR_PREFIX)
        || path.starts_with(FONTS_PREFIX);
    if let Some(response) = super::precompressed::answer(&request).await {
        return response;
    }
    let mut response = next.run(request).await;
    if is_immutable && response.status().is_success() {
        set_default(&mut response, "cache-control", IMMUTABLE);
    }
    response
}

fn replace(response: &mut Response, name: &'static str, value: &'static str) {
    response.headers_mut().insert(
        HeaderName::from_static(name),
        HeaderValue::from_static(value),
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versioned_ocr_worker_uses_the_self_only_asset_policy() {
        assert!(is_script_asset("/ocr/pdf/6.0.1/worker.min.js"));
        assert!(is_script_asset(
            "/ocr/pdf/6.0.1/tesseract-core-lstm.wasm.js"
        ));
        assert!(is_wasm_asset("/ocr/pdf/6.0.1/tesseract-core-lstm.wasm"));
        assert!(!is_script_asset("/ocr/other/worker.min.js"));
        assert!(!is_script_asset("/ocr/pdf/6.0.1/other.js"));
        assert!(!is_wasm_asset("/ocr/pdf/6.0.1/other.wasm"));
    }

    #[test]
    fn only_tex_editor_can_submit_to_overleaf() {
        assert!(
            page_policy("test", "/files/123/edit/tex")
                .contains("form-action 'self' https://www.overleaf.com/docs;")
        );
        for path in [
            "/files",
            "/files/123/edit/other",
            "/files/x/edit/tex",
            "/files/123/edit/tex/more",
        ] {
            assert!(page_policy("test", path).contains("form-action 'self';"));
        }
    }
}
