use acloud_api::{AdminRemovedAppView, StoreAppState, StoreAppView, StoreOfferView, StoreSection};
use acloud_apps::{DEFAULT_COMPONENT_SCOPE, PluginArtwork, release_day};
use acloud_base::secret::unix_now;
use acloud_core::Cloud;
use acloud_files::delivery::Span;
use acloud_plugins::RegistryClient;
use acloud_plugins::listing::localized;
use axum::body::Body;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::Response;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::handlers::installing;
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;
use crate::support::by::Operator;
use crate::support::props::lazy_page;

use crate::http::{Failure, Result};
use crate::services::store::catalog::{self, App};
use crate::services::store::{offer, package, views};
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
}

pub(crate) async fn index(
    Authenticated(person): Authenticated<Account>,
    runtime: Inject<ComponentRuntime>,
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
                ComponentRuntime::clone(&runtime),
                person.user.id,
                query,
                headers,
            ),
        ),
    ))
}

async fn store_data(
    cloud: Cloud,
    runtime: ComponentRuntime,
    user_id: i64,
    query: StoreQuery,
    headers: HeaderMap,
) -> Result<Value> {
    let section = match query.section.as_deref() {
        Some("installed") => StoreSection::Installed,
        Some("updates") => StoreSection::Updates,
        _ => StoreSection::Discover,
    };
    let filter = views::Filter {
        section,
        category: query.category.filter(|category| !category.is_empty()),
        query: query.q.unwrap_or_default(),
    };
    let found = catalog::load_for(&cloud, &runtime, &headers).await?;
    let mut view = views::page(&found, filter, &release_day(unix_now()));
    if section == StoreSection::Installed {
        view.removed = removed_apps(&cloud).await?;
    }
    let installations = installing::shown(&runtime, user_id, &found).await;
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
    runtime: Inject<ComponentRuntime>,
    Params(id): Params<String>,
    Query(query): Query<AppQuery>,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    arrived: Request,
) -> Result<Page> {
    let operator = Operator::arrived(&person, &arrived);
    Ok(inertia::render(
        "store/App",
        lazy_page(
            &["app", "installations"],
            app_data(
                Cloud::clone(&cloud),
                ComponentRuntime::clone(&runtime),
                RegistryClient::clone(&client),
                (operator, id, query),
                arrived.headers().clone(),
            ),
        ),
    ))
}

async fn app_data(
    cloud: Cloud,
    runtime: ComponentRuntime,
    client: RegistryClient,
    (operator, id, query): (Operator, String, AppQuery),
    headers: HeaderMap,
) -> Result<Value> {
    let found = catalog::load_for(&cloud, &runtime, &headers).await?;
    let cards: Vec<_> = found
        .apps
        .iter()
        .map(|app| views::card(app, &found.language))
        .collect();
    let side = views::side(&cards);
    let app = found
        .apps
        .iter()
        .find(|app| app.id == id)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let language = &found.language;
    let card = views::card(app, language);
    let installations = installing::shown(&runtime, operator.id(), &found).await;
    let is_wanted = query.install.is_some() && !runtime.installations().is_preparing(&id);
    let wants_offer = is_wanted && card.state != StoreAppState::Installed;
    let offer = if wants_offer {
        offer_for(&cloud, &client, app, language, &operator).await?
    } else {
        None
    };
    let app = StoreAppView {
        description: localized(&app.listing.descriptions, language, &app.description).to_owned(),
        publisher: app.publisher.clone(),
        screenshots: views::screenshots(app, language),
        video_url: app
            .listing
            .video
            .as_deref()
            .and_then(|path| app.pictures.get(path))
            .cloned(),
        releases: views::releases(app, language),
        permissions: views::described(views::app_permissions(app), language),
        languages: views::languages(app),
        licences_url: app.pictures.get(package::LICENCES).cloned(),
        categories: side.categories,
        updates: side.updates,
        offer,
        card,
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
    match package::fetch(client, &offered.registry, &offered.entry).await {
        Ok(found) => Ok(Some(
            offer::offer(
                &operator.by(cloud),
                cloud,
                offered,
                &found,
                (app.installed.as_ref(), language),
            )
            .await?,
        )),
        Err(error) => Ok(Some(StoreOfferView {
            registry_id: offered.registry.id.clone(),
            sha256: offered.entry.sha256.clone(),
            revision: revision(cloud).await?,
            permissions: Vec::new(),
            connections: Vec::new(),
            subscriptions: Vec::new(),
            choices: Vec::new(),
            is_asking_for_more: false,
            is_sending_personal_data: false,
            turns_on: false,
            blocked: Some(error.to_string()),
        })),
    }
}

pub async fn artwork(
    Params(sha256): Params<String>,
    method: Method,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
) -> Result<Response> {
    let file = acloud_apps::artwork::find(&mut *cloud.connection().await?, &sha256)
        .await?
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    serve_artwork(file, method, headers, &cloud).await
}

pub(crate) async fn serve_artwork(
    file: PluginArtwork,
    method: Method,
    headers: HeaderMap,
    cloud: &Cloud,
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
                .read(&file.blob_hash, start..start.saturating_add(length))
                .await?,
        )
    };
    builder
        .header(header::CONTENT_LENGTH, length)
        .body(body)
        .map_err(|error| Failure::from(laravel::Error::new(500, error)))
}

async fn revision(cloud: &Cloud) -> Result<i64> {
    let mut c = cloud.connection().await?;
    Ok(acloud_apps::standing(&mut c, DEFAULT_COMPONENT_SCOPE)
        .await?
        .revision)
}
