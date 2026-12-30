use axum::Extension;
use axum::body::{Body, Bytes};
use axum::http::Method;
use axum::http::request::Parts;
use laravel::http::{HeaderMap, StatusCode};
use laravel::prelude::*;

use acloud_core::Cloud;
use acloud_platform::Host;
use acloud_rights::zones::TrustContext;
use acloud_runtime::{Caller, Identity, Scope, TenantId, Zone};

use crate::http::app_answer;
use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::component_runtime::{
    Engine, HttpReply, HttpRequest, RefusedResponse, forwarded_headers, response_headers,
};
use crate::support::Account;

const MAX_PATH_BYTES: usize = 2048;

struct Incoming {
    parts: Parts,
    body: Bytes,
}

pub(crate) async fn root(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    served: (Inject<Cloud>, Inject<Host>, Inject<Engine>),
    parts: Parts,
    body: Bytes,
) -> Result<Response> {
    let caller = caller(&account, &zone);
    let incoming = Incoming { parts, body };
    forward(served, &plugin, "", (account.user.id, caller), incoming).await
}

pub(crate) async fn path(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, rest)): Params<(String, String)>,
    served: (Inject<Cloud>, Inject<Host>, Inject<Engine>),
    parts: Parts,
    body: Bytes,
) -> Result<Response> {
    let caller = caller(&account, &zone);
    let incoming = Incoming { parts, body };
    forward(served, &plugin, &rest, (account.user.id, caller), incoming).await
}

pub(crate) fn caller(account: &Account, zone: &ResolvedZone) -> Caller {
    caller_of(account.user.id, &zone.trust)
}

pub(super) fn caller_of(user: i64, trust: &TrustContext) -> Caller {
    let scope = acloud_apps::DEFAULT_COMPONENT_SCOPE;
    Caller {
        scope: Scope::new(scope),
        tenant: TenantId::new(scope),
        zone: Zone::new(trust.zone_id.as_str()),
        identity: Identity::User(user.to_string().into()),
        read_only: false,
        agent_key: None,
        is_unattended: false,
        is_guest: false,
        is_by_hand: false,
    }
}

pub(super) fn pressing(caller: Caller, method: &Method) -> Caller {
    Caller {
        is_by_hand: !method.is_safe(),
        ..caller
    }
}

async fn forward(
    (cloud, host, runtime): (Inject<Cloud>, Inject<Host>, Inject<Engine>),
    plugin: &str,
    rest: &str,
    (person, caller): (i64, Caller),
    incoming: Incoming,
) -> Result<Response> {
    refuse_other_sites(&incoming.parts.headers)?;
    let caller = pressing(caller, &incoming.parts.method);
    let request = plugin_request(rest, incoming)?;
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    let reply = flight
        .handle_http(plugin, caller.clone(), request)
        .await
        .map_err(runtime_failure)?;
    let HttpReply {
        status,
        mut headers,
        body,
    } = reply;
    let (body, media_type) = app_answer::body(&cloud, (&host, &caller, person), plugin, body)
        .await
        .map_err(|status| Failure::from(laravel::abort(status.as_u16())))?;
    let is_typed = headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("content-type"));
    if let Some(media_type) = media_type.filter(|_| !is_typed) {
        headers.push(("content-type".to_owned(), media_type));
    }
    plugin_response(plugin, (status, headers), body)
}

pub(super) fn refuse_other_sites(headers: &HeaderMap) -> Result<()> {
    let site = headers
        .get("sec-fetch-site")
        .and_then(|value| value.to_str().ok());
    if matches!(site, Some("cross-site" | "same-site")) {
        return Err(Failure::from(laravel::abort(403)));
    }
    Ok(())
}

fn plugin_request(rest: &str, incoming: Incoming) -> Result<HttpRequest> {
    let method = match incoming.parts.method.as_str() {
        "GET" => "get",
        "HEAD" => "head",
        "POST" => "post",
        "PUT" => "put",
        "PATCH" => "patch",
        "DELETE" => "delete",
        "OPTIONS" => "options",
        _ => return Err(Failure::from(laravel::abort(405))),
    };
    let path = format!("/{rest}");
    let query = incoming.parts.uri.query().unwrap_or_default();
    if path.len() + query.len() > MAX_PATH_BYTES {
        return Err(Failure::from(laravel::abort(414)));
    }
    Ok(HttpRequest {
        method,
        path,
        query: query.to_owned(),
        headers: forwarded_headers(&incoming.parts.headers),
        body: incoming.body,
    })
}

fn plugin_response(
    plugin: &str,
    (status, headers): (u16, Vec<(String, String)>),
    body: Body,
) -> Result<Response> {
    let refused = |_: RefusedResponse| {
        tracing::warn!(plugin, "a plugin response was refused");
        Failure::from(laravel::abort(502))
    };
    let headers = response_headers(plugin, status, headers).map_err(refused)?;
    let status = StatusCode::from_u16(status).map_err(|_| refused(RefusedResponse))?;
    let mut response = (status, body).into_response();
    let target = response.headers_mut();
    target.remove("content-type");
    for name in headers.keys() {
        for value in headers.get_all(name) {
            target.append(name.clone(), value.clone());
        }
    }
    Ok(response)
}
