use acloud_core::Cloud;
use acloud_core::capabilities::now_millis;
use acloud_core::plugins::ComponentPageRef;
use axum::Extension;
use axum::body::Bytes;
use axum::http::Method;
use axum::http::request::Parts;
use laravel::http::{HeaderMap, StatusCode};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::Value;

use crate::config::CallsConfig;
use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::handlers::plugin_calls::CALLS;
use crate::http::handlers::plugin_files::{attached, links};
use crate::http::handlers::plugin_watch::{self, Watching};
use crate::http::handlers::store::serve_artwork;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::middleware::{PageMedia, require_media};
use crate::http::{Failure, Result};
use crate::services::component_runtime::{ComponentRuntime, Flight, PageVisit, RuntimeFailure};
use crate::support::Account;
use crate::support::plugin_page::{self, Asked, PageAnswer, PluginRef, ShownPage, address};

const MAX_PATH_BYTES: usize = 2048;

struct Incoming {
    parts: Parts,
    body: Bytes,
}

pub(crate) async fn root(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    runtime: Inject<ComponentRuntime>,
    parts: Parts,
    body: Bytes,
) -> Result<Response> {
    let incoming = Incoming { parts, body };
    let caller = caller(&account, &zone);
    visit(&runtime, &plugin, "", caller, incoming).await
}

pub(crate) async fn path(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, rest)): Params<(String, String)>,
    runtime: Inject<ComponentRuntime>,
    parts: Parts,
    body: Bytes,
) -> Result<Response> {
    let incoming = Incoming { parts, body };
    let caller = caller(&account, &zone);
    visit(&runtime, &plugin, &rest, caller, incoming).await
}

pub(crate) async fn logo(
    Params((plugin, sha256)): Params<(String, String)>,
    method: Method,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
) -> Result<axum::response::Response> {
    let file = cloud
        .plugins
        .logo(&plugin)
        .await?
        .filter(|file| file.sha256 == sha256)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    serve_artwork(file, method, headers, &cloud).await
}

const LOAD_PATIENCE: std::time::Duration = std::time::Duration::from_secs(1);

async fn visit(
    runtime: &ComponentRuntime,
    plugin: &str,
    rest: &str,
    caller: acloud_runtime::Caller,
    incoming: Incoming,
) -> Result<Response> {
    refuse_other_sites(&incoming.parts.headers)?;
    let media = incoming.parts.extensions.get::<PageMedia>().cloned();
    let asked = asked(&incoming.parts.headers);
    let headers = incoming.parts.headers.clone();
    let mut request = page_visit(rest, incoming)?;
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    let is_visit = request.method == "get" && matches!(asked, Asked::Visit);
    let Some(page) = opened(runtime, &flight, plugin, &caller, is_visit).await? else {
        return preparing(&flight, plugin).await;
    };
    if request.method != "get" {
        request.files = attached(&flight, plugin, &caller, &headers).await?;
    }
    if laravel::config().section::<CallsConfig>().enabled()
        && flight.person_using(plugin, &caller, CALLS).await.is_ok()
    {
        require_media(media.as_ref())?;
    }
    let logo = flight.logo_of(plugin).await.map_err(runtime_failure)?;
    let drawn = now_millis();
    let answer = flight
        .handle_page(plugin, caller.clone(), request)
        .await
        .map_err(runtime_failure)?;
    let watching = match &answer {
        PageAnswer::Page(shown) => {
            plugin_watch::address(plugin, &caller, drawn, &shown.watch).await?
        }
        _ => None,
    };
    let shown = Shown {
        plugin: PluginRef::new(
            plugin,
            page,
            logo,
            plugin_page::language(
                header(&headers, "cookie"),
                header(&headers, "accept-language"),
            ),
        )?,
        watching,
    };
    respond(shown, asked, answer, &caller)
}

async fn opened(
    runtime: &ComponentRuntime,
    flight: &Flight,
    plugin: &str,
    caller: &acloud_runtime::Caller,
    is_visit: bool,
) -> Result<Option<ComponentPageRef>> {
    if is_visit && !is_loaded_soon(flight).await {
        return Ok(None);
    }
    match flight.open_page(plugin, caller).await {
        Err(RuntimeFailure::NoEndpoint)
            if is_visit && runtime.installations().is_preparing(plugin) =>
        {
            Ok(None)
        }
        opened => Ok(Some(opened.map_err(runtime_failure)?)),
    }
}

async fn is_loaded_soon(flight: &Flight) -> bool {
    tokio::time::timeout(LOAD_PATIENCE, flight.lease())
        .await
        .is_ok()
}

async fn preparing(flight: &Flight, plugin: &str) -> Result<Response> {
    let name = flight
        .name_of(plugin)
        .await
        .map_err(runtime_failure)?
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    Ok(inertia::render(
        "plugins/View",
        props! { preparing => inertia::always(name) },
    )
    .into_response())
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn asked(headers: &HeaderMap) -> Asked {
    if header(headers, "x-plugin-call") == Some("1") {
        Asked::Call
    } else {
        Asked::Visit
    }
}

fn page_visit(rest: &str, incoming: Incoming) -> Result<PageVisit> {
    let method = match incoming.parts.method.as_str() {
        "GET" | "HEAD" => "get",
        "POST" => "post",
        "PUT" => "put",
        "PATCH" => "patch",
        "DELETE" => "delete",
        _ => return Err(Failure::from(laravel::abort(405))),
    };
    let path = format!("/{rest}");
    let query = incoming.parts.uri.query().unwrap_or_default().to_owned();
    if path.len() + query.len() > MAX_PATH_BYTES {
        return Err(Failure::from(laravel::abort(414)));
    }
    let headers = &incoming.parts.headers;
    let kind = header(headers, "content-type").unwrap_or_default();
    let is_json = kind.starts_with("application/json");
    if !incoming.body.is_empty() && !is_json {
        return Err(Failure::from(laravel::abort(415)));
    }
    let only = header(headers, "x-inertia-partial-data")
        .unwrap_or_default()
        .split(',')
        .filter_map(|name| name.strip_prefix("data."))
        .map(str::to_owned)
        .collect();
    let input = String::from_utf8(incoming.body.to_vec())
        .map_err(|_| Failure::from(laravel::abort(400)))?;
    Ok(PageVisit {
        method,
        path,
        query,
        input,
        only,
        files: Vec::new(),
    })
}

struct Shown {
    plugin: PluginRef,
    watching: Option<Watching>,
}

fn respond(
    shown: Shown,
    asked: Asked,
    answer: PageAnswer,
    caller: &acloud_runtime::Caller,
) -> Result<Response> {
    match answer {
        PageAnswer::Page(page) if asked == Asked::Visit => show(shown, page, caller),
        PageAnswer::Redirect(path) if asked == Asked::Visit => address(&shown.plugin.id, &path)
            .map(|target| Redirect::to(&target).into_response())
            .ok_or_else(failed),
        PageAnswer::Data(value) if asked == Asked::Call => {
            Ok(Json(serde_json::json!({ "data": json(&value)? })).into_response())
        }
        PageAnswer::Done if asked == Asked::Call => Ok(StatusCode::NO_CONTENT.into_response()),
        PageAnswer::Done => Ok(Redirect::back().into_response()),
        PageAnswer::Invalid(failures) => Err(invalid(failures)),
        PageAnswer::NotFound => Err(Failure::from(laravel::abort(404))),
        PageAnswer::Denied => Err(Failure::from(laravel::abort(403))),
        PageAnswer::Page(_)
        | PageAnswer::Redirect(_)
        | PageAnswer::Data(_)
        | PageAnswer::Failed => Err(failed()),
    }
}

fn show(shown: Shown, page: ShownPage, caller: &acloud_runtime::Caller) -> Result<Response> {
    let Shown { plugin, watching } = shown;
    let files = links(&plugin.id, caller, &page.files)?;
    let data = json(&page.props)?;
    Ok(inertia::render(
        "plugins/View",
        props! {
            plugin => inertia::always(plugin),
            view => inertia::always(page.name),
            files => inertia::always(files),
            watching => inertia::always(watching),
            data,
        },
    )
    .into_response())
}

fn failed() -> Failure {
    Failure::from(laravel::abort(500))
}

fn json(text: &str) -> Result<Value> {
    serde_json::from_str(text).map_err(|error| Failure::from(laravel::Error::new(500, error)))
}

fn invalid(failures: Vec<(String, String)>) -> Failure {
    let mut input = InvalidInput::new();
    for (field, reason) in failures {
        input.add(field, reason);
    }
    Failure::from(laravel::Error::from(input))
}
