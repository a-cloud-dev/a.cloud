use axum::Extension;
use axum::body::Bytes;
use axum::http::request::Parts;
use laravel::http::HeaderMap;
use laravel::prelude::*;

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{ComponentRuntime, PageVisit};
use crate::support::Account;
use crate::support::plugin_page::{self, Asked, PluginRef};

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

async fn visit(
    runtime: &ComponentRuntime,
    plugin: &str,
    rest: &str,
    caller: acloud_runtime::Caller,
    incoming: Incoming,
) -> Result<Response> {
    refuse_other_sites(&incoming.parts.headers)?;
    let asked = asked(&incoming.parts.headers);
    let request = page_visit(rest, incoming)?;
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    let page = flight
        .open_page(plugin, &caller)
        .await
        .map_err(runtime_failure)?;
    let answer = flight
        .handle_page(plugin, caller, request)
        .await
        .map_err(runtime_failure)?;
    plugin_page::respond(PluginRef::new(plugin, page)?, asked, answer)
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
    let is_json =
        header(headers, "content-type").is_some_and(|kind| kind.starts_with("application/json"));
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
    })
}
