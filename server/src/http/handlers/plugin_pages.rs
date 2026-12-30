use crate::http::handlers::file_content::share_of;
use acloud_apps::ComponentPageRef;
use acloud_core::Cloud;
use acloud_platform::now_millis;
use acloud_rights::zones::ClientAddress;
use acloud_runtime::{Absence, Identity};
use axum::Extension;
use axum::body::Bytes;
use axum::http::Method;
use axum::http::request::Parts;
use laravel::http::{HeaderMap, StatusCode};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::Value;

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::handlers::begun_page::{held_back, refused as refused_by_hold};
use crate::http::handlers::plugin_api::{caller, pressing, refuse_other_sites};
use crate::http::handlers::plugin_files::{attached, links};
use crate::http::handlers::plugin_watch::{self, Watching};
use crate::http::handlers::store::serve_artwork;
use crate::http::handlers::unopened::unopened;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{
    Engine, Flight, Installations, PageVisit, RuntimeFailure,
};
use crate::support::Account;
use crate::support::plugin_page::{self, Asked, PageAnswer, PluginRef, ShownPage, address};

const MAX_PATH_BYTES: usize = 2048;
pub(super) const VIEW: &str = "plugins/View";
const OF_THE_PAGE: [&str; 6] = ["data", "files", "plugin", "preparing", "view", "watching"];

fn not_opened(error: RuntimeFailure) -> Failure {
    match error {
        RuntimeFailure::NoApps => Failure::from(laravel::abort(404)),
        other => runtime_failure(other),
    }
}

struct Incoming {
    parts: Parts,
    body: Bytes,
}

pub(crate) async fn root(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    (cloud, runtime): (Inject<Cloud>, Inject<Engine>),
    parts: Parts,
    body: Bytes,
) -> Result<Response> {
    let caller = held_back(&cloud, caller(&account, &zone), (&plugin, ""), &parts).await?;
    let incoming = Incoming { parts, body };
    visit((&cloud, &runtime), &plugin, "", caller, incoming).await
}

pub(crate) async fn path(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, rest)): Params<(String, String)>,
    (cloud, runtime): (Inject<Cloud>, Inject<Engine>),
    parts: Parts,
    body: Bytes,
) -> Result<Response> {
    let caller = held_back(&cloud, caller(&account, &zone), (&plugin, &rest), &parts).await?;
    let incoming = Incoming { parts, body };
    visit((&cloud, &runtime), &plugin, &rest, caller, incoming).await
}

pub(crate) async fn logo(
    Params((plugin, sha256)): Params<(String, String)>,
    method: Method,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    address: Option<Extension<ClientAddress>>,
) -> Result<axum::response::Response> {
    let file = acloud_apps::artwork::logo(&mut *cloud.connection().await?, &plugin)
        .await?
        .filter(|file| file.sha256 == sha256)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    serve_artwork(file, method, headers, &cloud, share_of(&cloud, address)).await
}

const LOAD_PATIENCE: std::time::Duration = std::time::Duration::from_secs(1);

async fn visit(
    (cloud, runtime): (&Cloud, &Engine),
    plugin: &str,
    rest: &str,
    caller: acloud_runtime::Caller,
    incoming: Incoming,
) -> Result<Response> {
    refuse_other_sites(&incoming.parts.headers)?;
    let caller = pressing(caller, &incoming.parts.method);
    let asked = asked(&incoming.parts.headers);
    let headers = incoming.parts.headers.clone();
    let mut request = page_visit(rest, incoming)?;
    let (link, path) = (address_of(&request), request.path.clone());
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    let is_visit = request.method == "get" && matches!(asked, Asked::Visit);
    let Some(page) = opened(&flight, plugin, &caller, is_visit).await? else {
        return Ok(preparing(plugin));
    };
    let person = person(&caller);
    let is_new = is_new_to_the_page(&headers, &page, person);
    if is_visit && !is_new && is_for_the_shell(&headers) {
        return Ok(inertia::render(VIEW, props! {}).into_response());
    }
    if is_visit && let Some(absence) = flight.absences().await.get(plugin) {
        return Ok(absent(*absence, plugin));
    }
    if request.method != "get" {
        request.files = attached(plugin, &caller, &headers).await?;
    }
    if is_new {
        request.only.clear();
    }
    let drawn = now_millis();
    let answer = flight.handle_page(plugin, caller.clone(), request).await;
    if let Some(failure) = refused_by_hold(cloud, &caller, (plugin, &path), &answer).await? {
        return Err(failure);
    }
    let answer = answer.map_err(runtime_failure)?;
    if is_visit
        && matches!(answer, PageAnswer::NotFound | PageAnswer::Denied)
        && let Some(offered) = unopened(cloud, plugin, &caller, &link).await?
    {
        return Ok(offered);
    }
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
            person,
            plugin_page::language(
                header(&headers, "cookie"),
                header(&headers, "accept-language"),
            ),
        )?,
        watching,
        is_new,
    };
    respond(shown, asked, answer, &caller)
}

async fn opened(
    flight: &Flight,
    plugin: &str,
    caller: &acloud_runtime::Caller,
    is_visit: bool,
) -> Result<Option<ComponentPageRef>> {
    if is_visit && !is_loaded_soon(flight).await {
        return Ok(None);
    }
    match flight.open_page(plugin, caller).await {
        Err(RuntimeFailure::NoApps | RuntimeFailure::NoEndpoint)
            if is_visit
                && laravel::resolve::<Installations>()
                    .await?
                    .is_preparing(plugin) =>
        {
            Ok(None)
        }
        opened => Ok(Some(opened.map_err(not_opened)?)),
    }
}

async fn is_loaded_soon(flight: &Flight) -> bool {
    tokio::time::timeout(LOAD_PATIENCE, flight.lease())
        .await
        .is_ok()
}

fn address_of(request: &PageVisit) -> String {
    match request.query.as_str() {
        "" => request.path.clone(),
        query => format!("{}?{query}", request.path),
    }
}

fn absent(absence: Absence, plugin: &str) -> Response {
    match absence {
        Absence::Preparing => preparing(plugin),
        Absence::NeedsUpdate => outdated(plugin),
        Absence::Refused => refused(plugin),
    }
}

fn preparing(plugin: &str) -> Response {
    inertia::render(
        VIEW,
        props! { preparing => inertia::always(plugin.to_owned()) },
    )
    .into_response()
}

fn outdated(plugin: &str) -> Response {
    inertia::render(
        "plugins/View",
        props! { outdated => inertia::always(plugin.to_owned()) },
    )
    .into_response()
}

fn refused(plugin: &str) -> Response {
    inertia::render(
        VIEW,
        props! { refused => inertia::always(plugin.to_owned()) },
    )
    .into_response()
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn person(caller: &acloud_runtime::Caller) -> Option<i64> {
    match &caller.identity {
        Identity::User(user) => user.parse().ok(),
        Identity::Service(_) => None,
    }
}

fn is_new_to_the_page(headers: &HeaderMap, page: &ComponentPageRef, person: Option<i64>) -> bool {
    header(headers, "x-plugin-edition")
        .is_some_and(|shown| shown != plugin_page::edition(page, person))
}

fn is_for_the_shell(headers: &HeaderMap) -> bool {
    let wanted = header(headers, "x-inertia-partial-data").unwrap_or_default();
    let mut names = wanted
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .peekable();
    header(headers, "x-inertia-partial-component") == Some(VIEW)
        && names.peek().is_some()
        && names.all(|name| {
            let first = name.split('.').next().unwrap_or(name);
            !OF_THE_PAGE.contains(&first)
        })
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
    is_new: bool,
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
        PageAnswer::NotFound | PageAnswer::Data(_) => Err(Failure::from(laravel::abort(404))),
        PageAnswer::Denied => Err(Failure::from(laravel::abort(403))),
        PageAnswer::Page(_) | PageAnswer::Redirect(_) | PageAnswer::Failed => Err(failed()),
    }
}

fn show(shown: Shown, page: ShownPage, caller: &acloud_runtime::Caller) -> Result<Response> {
    let Shown {
        plugin,
        watching,
        is_new,
    } = shown;
    let files = links(&plugin.id, caller, &page.files)?;
    let data = json(&page.props)?;
    let data = if is_new {
        inertia::always(data)
    } else {
        inertia::IntoProp::into_prop(data)
    };
    Ok(inertia::render(
        VIEW,
        props! {
            plugin => inertia::always(plugin),
            view => inertia::always(page.name),
            files => inertia::always(files),
            watching => inertia::always(watching),
            data => data,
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
