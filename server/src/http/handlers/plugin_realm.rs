use std::sync::LazyLock;

use acloud_apps::Coding;
use axum::Extension;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use laravel::http::StatusCode;
use laravel::http::header::{self, HeaderName, HeaderValue};
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::handlers::plugin_api;
use crate::http::middleware::precompressed::accepted;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::component_runtime::Engine;
use crate::support::Account;

const LAUNCHER: &str = include_str!("../../../resources/js/remote/realm/launcher.js");

static DOCUMENT: LazyLock<String> = LazyLock::new(|| {
    format!(
        r#"<!DOCTYPE html><meta charset="utf-8"><title>plugin</title><script>{LAUNCHER}</script>"#
    )
});

static POLICY: LazyLock<String> = LazyLock::new(|| realm_policy(LAUNCHER));

fn realm_policy(launcher: &str) -> String {
    let hash = STANDARD.encode(Sha256::digest(launcher.as_bytes()));
    format!(
        "sandbox allow-scripts; default-src 'none'; script-src 'sha256-{hash}' blob:; worker-src blob:; \
         connect-src 'none'; form-action 'none'; base-uri 'none'; frame-ancestors 'self'"
    )
}

pub async fn show() -> Result<Response> {
    with_headers(
        Response::new((StatusCode::OK, DOCUMENT.as_str())),
        &[
            ("content-type", "text/html; charset=utf-8"),
            ("content-security-policy", POLICY.as_str()),
            ("referrer-policy", "no-referrer"),
            ("x-content-type-options", "nosniff"),
            ("x-dns-prefetch-control", "off"),
            (
                "permissions-policy",
                "camera=(), microphone=(), geolocation=()",
            ),
            ("cache-control", "no-cache"),
        ],
    )
}

pub(crate) async fn bundle(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, file)): Params<(String, String)>,
    runtime: Inject<Engine>,
    request: Request,
) -> Result<Response> {
    let digest = file
        .strip_suffix(".js")
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let coding = [Coding::Brotli, Coding::Gzip]
        .into_iter()
        .find(|coding| accepted(&request, coding.name()));
    let sent = runtime
        .flight()
        .await
        .map_err(runtime_failure)?
        .page_bundle(
            &plugin,
            &plugin_api::caller(&account, &zone),
            (digest, coding),
        )
        .await
        .map_err(runtime_failure)?;
    let mut response = with_headers(
        Response::new((StatusCode::OK, sent.bytes)),
        &[
            ("content-type", "application/octet-stream"),
            ("content-security-policy", "default-src 'none'; sandbox"),
            ("x-content-type-options", "nosniff"),
            ("cache-control", "private, max-age=31536000, immutable"),
        ],
    )?;
    let headers = response.headers_mut();
    headers.append(header::VARY, HeaderValue::from_static("accept-encoding"));
    if let Some(coding) = coding.filter(|_| sent.is_encoded) {
        headers.insert(
            header::CONTENT_ENCODING,
            HeaderValue::from_static(coding.name()),
        );
    }
    Ok(response)
}

fn with_headers(mut response: Response, headers: &[(&'static str, &str)]) -> Result<Response> {
    for (name, value) in headers {
        let value = HeaderValue::from_str(value)
            .map_err(|error| Failure::from(laravel::Error::new(500, error)))?;
        response
            .headers_mut()
            .insert(HeaderName::from_static(name), value);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_policy_allows_only_the_launcher_and_its_blob_worker() {
        let policy = realm_policy("launch()");

        assert!(
            policy.starts_with("sandbox allow-scripts; default-src 'none'; script-src 'sha256-")
        );
        assert!(policy.contains("' blob:; worker-src blob:; connect-src 'none'; "));
        assert!(!policy.contains("unsafe"));
    }
}
