use acloud_api::{AboutView, AppLicences, InstalledApp};
use acloud_core::Cloud;
use acloud_core::plugins::{INSTALLED_ARTWORK, PluginArtwork};
use acloud_dav::ClientAddress;
use axum::Extension;
use axum::http::{HeaderMap, HeaderValue, Method, header};
use axum::response::{IntoResponse, Response};
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::config::CloudConfig;
use crate::http::handlers::file_content::share_of;
use crate::http::handlers::plugin_api::caller;
use crate::http::handlers::store::serve_artwork;
use crate::http::middleware::inertia::{installed_apps, language_of, resolved_zone};
use crate::http::{Failure, Result};
use crate::services::store::package;
use crate::support::Account;

const LICENCES: &str = include_str!("../../../../THIRD-PARTY-LICENCES.txt");

pub async fn show(
    config: Section<CloudConfig>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Page> {
    let mut apps: Vec<_> = packed_with_apps(&cloud, &request)
        .await?
        .into_iter()
        .map(|(app, texts)| AppLicences {
            href: format!("/about/licences/{}/{}", app.id, texts.sha256),
            name: app.name,
        })
        .collect();
    apps.sort_by_key(|app| app.name.to_lowercase());
    let about = AboutView {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        source_url: config.source_url.clone(),
        apps,
    };
    Ok(inertia::render("About", props! { about }))
}

pub async fn app_licences(
    Params((plugin, sha256)): Params<(String, String)>,
    method: Method,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    address: Option<Extension<ClientAddress>>,
    request: Request,
) -> Result<Response> {
    let (_, texts) = packed_with_apps(&cloud, &request)
        .await?
        .into_iter()
        .find(|(app, texts)| app.id == plugin && texts.sha256 == sha256)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    serve_artwork(texts, method, headers, &cloud, share_of(&cloud, address)).await
}

async fn packed_with_apps(
    cloud: &Cloud,
    request: &Request,
) -> Result<Vec<(InstalledApp, PluginArtwork)>> {
    let Some(account) = request.user::<Account>().await? else {
        return Ok(Vec::new());
    };
    let zone = resolved_zone(request, cloud).await?;
    let reader = Some(caller(&account, &zone));
    let apps = installed_apps(cloud, reader, language_of(request)).await?;
    let mut texts = cloud.plugins.list_artwork(INSTALLED_ARTWORK).await?;
    texts.retain(|file| file.path == package::LICENCES);
    Ok(apps
        .into_iter()
        .filter_map(|app| {
            let packed = texts.iter().find(|file| file.app == app.id)?.clone();
            Some((app, packed))
        })
        .collect())
}

pub async fn licences() -> Response {
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=3600"),
            ),
        ],
        LICENCES,
    )
        .into_response()
}
