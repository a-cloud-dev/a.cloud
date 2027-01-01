use crate::http::handlers::file_content::share_of;
use acloud_api::{
    AdminRemovedAppView, InstallationState, StoreAppState, StoreAppView, StoreOfferView,
    StoreSection,
};
use acloud_apps::{PluginArtwork, release_day};
use acloud_base::secret::unix_now;
use acloud_catalog::{App, Filter, fetch, offer, unavailable};
use acloud_core::Cloud;
use acloud_files::blobs::ReadShare;
use acloud_files::delivery::Span;
use acloud_plugins::RegistryClient;
use acloud_rights::zones::ClientAddress;
use axum::Extension;
use axum::body::Body;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::Response;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::handlers::admin_app_author;
use crate::http::handlers::installing;
use crate::services::catalog::{at, load_for};
use crate::services::component_runtime::Engine;
use crate::support::Account;
use crate::support::by::{self, Operator};
use crate::support::props::lazy_page;

use crate::http::{Failure, Result};
use crate::support::content::choose_span;

const ARTWORK_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

#[laravel::query]
pub(crate) struct StoreQuery {
    section: Option<String>,
    category: Option<String>,
    q: Option<String>,
}

#[laravel::query]
pub(crate) struct AppQuery {
    install: Option<String>,
    source: Option<String>,
}

pub(crate) async fn index(
    Authenticated(person): Authenticated<Account>,
    runtime: Inject<Engine>,
    Query(query): Query<StoreQuery>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "store/Store",
        lazy_page(
            &["view", "installations"],
            store_data(
                Cloud::clone(&cloud),
                Engine::clone(&runtime),
                person.user.id,
                query,
                headers,
            ),
        ),
    ))
}

async fn store_data(
    cloud: Cloud,
    runtime: Engine,
    user_id: i64,
    query: StoreQuery,
    headers: HeaderMap,
) -> Result<Value> {
    let section = match query.section.as_deref() {
        Some("installed") => StoreSection::Installed,
        Some("updates") => StoreSection::Updates,
        _ => StoreSection::Discover,
    };
    let filter = Filter {
        section,
        category: query.category.filter(|category| !category.is_empty()),
        query: query.q.unwrap_or_default(),
    };
    let found = load_for(&cloud, &runtime, &headers).await?;
    let mut view = found.page(filter, &release_day(unix_now()));
    if section == StoreSection::Installed {
        view.removed = removed_apps(&cloud).await?;
    }
    let installations = installing::shown(user_id, &found).await?;
    Ok(json!({ "view": view, "installations": installations }))
}

async fn removed_apps(cloud: &Cloud) -> Result<Vec<AdminRemovedAppView>> {
    let left = acloud_apps::left_behind(&mut *cloud.connection().await?).await?;
    Ok(left
        .into_iter()
        .map(|app| AdminRemovedAppView {
            id: app.id,
            name: app.name,
            removed_at: app.removed_at,
            size: app.size,
        })
        .collect())
}

pub(crate) async fn show(
    Authenticated(person): Authenticated<Account>,
    runtime: Inject<Engine>,
    Params(id): Params<String>,
    Query(query): Query<AppQuery>,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    arrived: Request,
) -> Result<Page> {
    let operator = by::operator(&person, &arrived);
    Ok(inertia::render(
        "store/App",
        lazy_page(
            &["app", "installations"],
            app_data(
                Cloud::clone(&cloud),
                Engine::clone(&runtime),
                RegistryClient::clone(&client),
                (operator, id, query),
                arrived.headers().clone(),
            ),
        ),
    ))
}

async fn app_data(
    cloud: Cloud,
    runtime: Engine,
    client: RegistryClient,
    (operator, id, query): (Operator, String, AppQuery),
    headers: HeaderMap,
) -> Result<Value> {
    let mut found = load_for(&cloud, &runtime, &headers).await?;
    if let Some(source) = &query.source {
        found.choose(&id, source);
    }
    let app = found
        .app(&id)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let language = &found.language;
    let installations = installing::shown(operator.id(), &found).await?;
    let is_preparing = installations
        .iter()
        .any(|one| one.id == id && one.state == InstallationState::Preparing);
    let is_wanted = query.install.is_some() && !is_preparing;
    let card = app.card(language);
    let wants_offer = is_wanted && (card.state != StoreAppState::Installed || card.cannot_start);
    let offer = if wants_offer {
        offer_for(&cloud, &client, app, language, &operator).await?
    } else {
        None
    };
    let app = StoreAppView {
        author_question: admin_app_author::asked(&cloud, &id).await?,
        ..found.view(app, offer)
    };
    Ok(json!({ "app": app, "installations": installations }))
}

async fn offer_for(
    cloud: &Cloud,
    client: &RegistryClient,
    app: &App,
    language: &str,
    operator: &Operator,
) -> Result<Option<StoreOfferView>> {
    let Some(offered) = &app.offered else {
        return Ok(None);
    };
    let at = at(cloud, client);
    Ok(Some(match fetch(&at, offered).await {
        Ok(found) => offer(&at, &operator.by(cloud), offered, &found, language).await?,
        Err(error) => unavailable(&at, offered, error.to_string()).await?,
    }))
}

pub async fn artwork(
    Params(sha256): Params<String>,
    method: Method,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    address: Option<Extension<ClientAddress>>,
) -> Result<Response> {
    let file = acloud_apps::artwork::find(&mut *cloud.connection().await?, &sha256)
        .await?
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    serve_artwork(file, method, headers, &cloud, share_of(&cloud, address)).await
}

pub(crate) async fn serve_artwork(
    file: PluginArtwork,
    method: Method,
    headers: HeaderMap,
    cloud: &Cloud,
    share: ReadShare,
) -> Result<Response> {
    let size = u64::try_from(file.size).unwrap_or(0);
    let quoted = format!("\"{}\"", file.sha256);
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, &file.media_type)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CONTENT_SECURITY_POLICY, ARTWORK_POLICY)
        .header(header::CACHE_CONTROL, "private, max-age=86400, immutable")
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ETAG, &quoted);
    let (builder, start, length) = match choose_span(&headers, &file.sha256, size) {
        Span::Whole => (builder, 0, size),
        Span::Part { start, end } => (
            builder
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}")),
            start,
            end - start + 1,
        ),
        Span::Unsatisfiable => (builder.status(StatusCode::RANGE_NOT_SATISFIABLE), 0, 0),
    };
    let body = if method == Method::HEAD || length == 0 {
        Body::empty()
    } else {
        let blobs = &cloud.blobs;
        Body::from_stream(
            blobs
                .read_for(share, &file.blob_hash, start..start.saturating_add(length))
                .await?,
        )
    };
    builder
        .header(header::CONTENT_LENGTH, length)
        .body(body)
        .map_err(|error| Failure::from(laravel::Error::new(500, error)))
}
