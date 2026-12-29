use crate::http::handlers::file_content::share_of;
use acloud_rights::zones::ClientAddress;
use std::sync::LazyLock;

use acloud_apps::{
    AssetVariant, DEFAULT_COMPONENT_SCOPE, LiveAsset,
    pages::{self, Edition},
};
use acloud_core::Cloud;
use acloud_runtime::{Caller, Error as RuntimeError};
use axum::Extension;
use axum::body::Body;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use laravel::http::StatusCode;
use laravel::http::header::{self, HeaderName, HeaderValue};
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::config::ClusterConfig;
use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::handlers::plugin_api::{caller, caller_of};
use crate::http::middleware::precompressed::accepted;
use crate::http::middleware::zone::{ResolvedZone, resolve_request_trust};
use crate::http::{Failure, Result};
use crate::services::catalog::SEAL;
use crate::services::component_runtime::{Engine, RuntimeFailure};
use crate::support::{Account, surface_pass};

const PUBLIC: &str = "public, max-age=31536000, immutable";
const PRIVATE: &str = "private, max-age=31536000, immutable";
const BOOT: &str = include_str!("../../../resources/js/remote/surface/boot.js");
const HOLD: &str = include_str!("../../../resources/js/remote/surface/hold.js");
const SCROLL: &str = include_str!("../../../resources/js/remote/surface/scroll.js");
const FIT: &str = include_str!("../../../resources/js/remote/surface/fit.js");
const STORE: &str = include_str!("../../../resources/js/remote/surface/store.js");
const DOCUMENT: &str = include_str!("../../../resources/js/remote/surface/document.html");
const POLICY: &str = include_str!("../../../resources/js/remote/surface/policy.txt");

static SCRIPT: LazyLock<String> =
    LazyLock::new(|| format!("{SEAL}{{{HOLD}{SCROLL}{FIT}{STORE}{BOOT}}}"));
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

fn app_key() -> Result<String> {
    laravel::config().app.key.clone().ok_or_else(|| {
        let reason = std::io::Error::other("the application has no key");
        Failure::from(laravel::Error::new(500, reason))
    })
}

async fn require_right(runtime: &Engine, plugin: &str, caller: &Caller) -> Result<()> {
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    match flight.open_page(plugin, caller).await {
        Ok(_) => Ok(()),
        Err(RuntimeFailure::Call(RuntimeError::Denied(_))) => Err(missing()),
        Err(other) => Err(runtime_failure(other)),
    }
}

pub(crate) async fn document(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, digest, surface)): Params<(String, String, String)>,
    cloud: Inject<Cloud>,
    runtime: Inject<Engine>,
    request: Request,
) -> Result<Response> {
    require_right(&runtime, &plugin, &caller(&account, &zone)).await?;
    let script = pages::surface(
        &mut *cloud.connection().await?,
        edition(&plugin, &digest),
        &surface,
    )
    .await?
    .ok_or_else(missing)?;
    let sealed = AssetVariant::Sealed.name();
    let holder = (plugin.as_str(), digest.as_str());
    let folder = surface_pass::add(sealed, &app_key()?, holder, account.user.id);
    let assets = format!(
        "{}/plugin-assets/{plugin}/{digest}/{folder}/",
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

pub(crate) async fn file(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, digest, path)): Params<(String, String, String)>,
    cloud: Inject<Cloud>,
    runtime: Inject<Engine>,
    request: Request,
) -> Result<Response> {
    require_right(&runtime, &plugin, &caller(&account, &zone)).await?;
    let wanted = Wanted {
        plugin: &plugin,
        digest: &digest,
        variant: AssetVariant::Sealed,
        path: &path,
    };
    let asset = match wanted.live(&cloud).await? {
        Some(asset) => asset,
        None => wanted.earlier(&cloud).await?.ok_or_else(missing)?,
    };
    serve(&cloud, &request, asset, PRIVATE).await
}

pub(crate) async fn asset(
    Params((plugin, digest, folder, path)): Params<(String, String, String, String)>,
    cloud: Inject<Cloud>,
    runtime: Inject<Engine>,
    request: Request,
) -> Result<Response> {
    let (folder, pass) = surface_pass::split(&folder);
    let variant = match folder {
        "sealed" => AssetVariant::Sealed,
        "open" => AssetVariant::Open,
        _ => return Err(missing()),
    };
    let wanted = Wanted {
        plugin: &plugin,
        digest: &digest,
        variant,
        path: &path,
    };
    if let Some(asset) = wanted.live(&cloud).await? {
        return serve(&cloud, &request, asset, PUBLIC).await;
    }
    let user = pass
        .and_then(|pass| Some((pass, app_key().ok()?)))
        .and_then(|(pass, key)| surface_pass::holder(pass, &key, (&plugin, &digest)))
        .ok_or_else(missing)?;
    let cluster = laravel::config().section::<ClusterConfig>().clone();
    let (_, trust) = resolve_request_trust(&request, &cloud, &cluster).await?;
    require_right(&runtime, &plugin, &caller_of(user, &trust)).await?;
    let asset = wanted.earlier(&cloud).await?.ok_or_else(missing)?;
    serve(&cloud, &request, asset, PRIVATE).await
}

struct Wanted<'a> {
    plugin: &'a str,
    digest: &'a str,
    variant: AssetVariant,
    path: &'a str,
}

fn edition<'a>(plugin: &'a str, assets_digest: &'a str) -> Edition<'a> {
    Edition {
        scope: DEFAULT_COMPONENT_SCOPE,
        plugin,
        assets_digest,
    }
}

impl Wanted<'_> {
    async fn live(&self, cloud: &Cloud) -> Result<Option<LiveAsset>> {
        let mut c = cloud.connection().await?;
        let edition = edition(self.plugin, self.digest);
        Ok(pages::live_asset(&mut c, edition, self.variant, self.path).await?)
    }

    async fn earlier(&self, cloud: &Cloud) -> Result<Option<LiveAsset>> {
        let mut c = cloud.connection().await?;
        let edition = edition(self.plugin, self.digest);
        Ok(pages::earlier_asset(&mut c, edition, self.variant, self.path).await?)
    }
}

async fn serve(
    cloud: &Cloud,
    request: &Request,
    asset: LiveAsset,
    caching: &str,
) -> Result<Response> {
    let compressed = asset.br_blob_hash.zip(asset.br_size);
    let has_variants = compressed.is_some();
    let (blob, size, coding) = match compressed.filter(|_| accepted(request, "br")) {
        Some((blob, size)) => (blob, size, "br"),
        None => (asset.blob_hash, asset.size, "identity"),
    };
    let size = u64::try_from(size).unwrap_or(0);
    let address = request.extension::<ClientAddress>().cloned();
    let share = share_of(cloud, address.map(Extension));
    let bytes = cloud.blobs.read_for(share, &blob, 0..size).await?;
    let mut response = answer(
        Body::from_stream(bytes),
        &[
            ("content-type", &asset.media_type),
            ("content-length", &size.to_string()),
            ("content-security-policy", "default-src 'none'; sandbox"),
            ("access-control-allow-origin", "*"),
            ("cross-origin-resource-policy", "cross-origin"),
            ("x-content-type-options", "nosniff"),
            ("cache-control", caching),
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

    const RENEWAL: &str = include_str!("../../../resources/js/remote/host/renewal.ts");

    #[test]
    fn a_page_waits_shorter_for_an_update_than_the_files_of_its_edition_stay() {
        let wait: i64 = RENEWAL
            .lines()
            .find_map(|line| line.strip_prefix("export const LONGEST_WAIT_MS = "))
            .map(|product| {
                let factors = product.split(" * ").map(|one| one.replace('_', ""));
                factors.filter_map(|one| one.parse::<i64>().ok()).product()
            })
            .unwrap_or(i64::MAX);

        assert!(wait >= 60_000);
        assert!(wait + 60_000 < acloud_apps::EARLIER_EDITION_SECONDS * 1000);
    }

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

    #[test]
    fn a_long_press_is_known_to_the_script_that_starts_a_surface_and_to_nothing_after_it() {
        assert_eq!(
            SCRIPT.strip_prefix(SEAL),
            Some(&*format!("{{{HOLD}{SCROLL}{FIT}{STORE}{BOOT}}}"))
        );
        assert!(HOLD.contains("const onHold = "));
        assert!(BOOT.contains("      onHold,\n"));
        assert!(STORE.contains("const storeOf = ") && BOOT.contains("store: storeOf(ask)"));
        assert!(SCROLL.contains("const tellScrolling = ") && BOOT.contains("tellScrolling]"));
    }
}
