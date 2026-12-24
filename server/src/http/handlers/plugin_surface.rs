use std::sync::LazyLock;

use acloud_core::Cloud;
use acloud_core::plugins::{AssetVariant, DEFAULT_COMPONENT_SCOPE};
use axum::body::Body;
use base64::{Engine, engine::general_purpose::STANDARD};
use laravel::http::StatusCode;
use laravel::http::header::{self, HeaderName, HeaderValue};
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::http::middleware::precompressed::accepted;
use crate::http::{Failure, Result};
use crate::services::store::SEAL;

const BOOT: &str = include_str!("../../../resources/js/remote/surface/boot.js");
const DOCUMENT: &str = include_str!("../../../resources/js/remote/surface/document.html");
const POLICY: &str = include_str!("../../../resources/js/remote/surface/policy.txt");

static SCRIPT: LazyLock<String> = LazyLock::new(|| format!("{SEAL}{BOOT}"));
static SCRIPT_HASH: LazyLock<String> =
    LazyLock::new(|| STANDARD.encode(Sha256::digest(SCRIPT.as_bytes())));

fn policy(assets: &str) -> String {
    POLICY
        .trim_end()
        .replace("{hash}", &SCRIPT_HASH)
        .replace("{assets}", assets)
        .replace("{webrtc}", "'block'")
        .replace('\n', "; ")
}

fn missing() -> Failure {
    Failure::from(laravel::abort(404))
}

pub async fn document(
    Params((plugin, digest, surface)): Params<(String, String, String)>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Response> {
    let script = cloud
        .plugins
        .live_surface(DEFAULT_COMPONENT_SCOPE, &plugin, &digest, &surface)
        .await?
        .ok_or_else(missing)?;
    let assets = format!(
        "{}/plugin-assets/{plugin}/{digest}/sealed/",
        request.origin()
    );
    let body = DOCUMENT
        .replace("{entry}", &format!("{assets}{script}"))
        .replace("{assets}", &assets)
        .replace("{script}", &SCRIPT);
    answer(
        Body::from(body),
        &[
            ("content-type", "text/html; charset=utf-8"),
            ("content-security-policy", &policy(&assets)),
            ("referrer-policy", "no-referrer"),
            ("x-content-type-options", "nosniff"),
            ("x-dns-prefetch-control", "off"),
            (
                "permissions-policy",
                "camera=(), microphone=(), geolocation=(), display-capture=()",
            ),
            ("cache-control", "no-cache"),
        ],
    )
}

pub async fn asset(
    Params((plugin, digest, variant, path)): Params<(String, String, String, String)>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Response> {
    let variant = match variant.as_str() {
        "sealed" => AssetVariant::Sealed,
        "open" => AssetVariant::Open,
        _ => return Err(missing()),
    };
    let asset = cloud
        .plugins
        .live_asset(DEFAULT_COMPONENT_SCOPE, &plugin, &digest, variant, &path)
        .await?
        .ok_or_else(missing)?;
    let compressed = asset.br_blob_hash.zip(asset.br_size);
    let has_variants = compressed.is_some();
    let (blob, size, coding) = match compressed.filter(|_| accepted(&request, "br")) {
        Some((blob, size)) => (blob, size, "br"),
        None => (asset.blob_hash, asset.size, "identity"),
    };
    let size = u64::try_from(size).unwrap_or(0);
    let bytes = cloud.blobs.read(&blob, 0, size).await?;
    let mut response = answer(
        Body::from_stream(bytes),
        &[
            ("content-type", &asset.media_type),
            ("content-length", &size.to_string()),
            ("content-security-policy", "default-src 'none'; sandbox"),
            ("access-control-allow-origin", "*"),
            ("cross-origin-resource-policy", "cross-origin"),
            ("x-content-type-options", "nosniff"),
            ("cache-control", "public, max-age=31536000, immutable"),
        ],
    )?;
    if coding != "identity" {
        response
            .headers_mut()
            .insert(header::CONTENT_ENCODING, HeaderValue::from_static(coding));
    }
    if has_variants {
        response
            .headers_mut()
            .insert(header::VARY, HeaderValue::from_static("accept-encoding"));
    }
    Ok(response)
}

fn answer(body: Body, headers: &[(&'static str, &str)]) -> Result<Response> {
    let mut response = Response::new((StatusCode::OK, body));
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
    fn a_surface_reaches_only_its_own_assets() {
        let policy = policy("https://cloud.test/plugin-assets/a/b/sealed/");

        assert!(
            policy.starts_with(
                "sandbox allow-scripts allow-modals allow-forms; default-src 'none'; "
            )
        );
        assert!(policy.contains("; form-action 'none'; "));
        assert!(!policy.contains("allow-same-origin") && !policy.contains("strict-dynamic"));
        assert!(!policy.contains("'self';") || policy.ends_with("webrtc 'block'"));
        assert!(!policy.contains('{') && !policy.contains('\n'));
    }
}
