use axum::Extension;
use axum::body::{Body, Bytes};
use axum::http::request::Parts;
use laravel::http::{HeaderMap, Method, StatusCode};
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
    let caller = held_back(caller(&account, &zone), &plugin, "", &parts);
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
    let caller = held_back(caller(&account, &zone), &plugin, &rest, &parts);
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

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn app_of(address: &str) -> Option<&str> {
    let (_, rest) = address.split_once("://")?;
    let (_, path) = rest.split_once('/')?;
    path.strip_prefix("apps/")?.split(['/', '?', '#']).next()
}

fn is_followed_from_another_app(plugin: &str, rest: &str, parts: &Parts) -> bool {
    let is_start = rest.is_empty() && parts.uri.query().unwrap_or_default().is_empty();
    !is_start
        && text(&parts.headers, "sec-fetch-dest") == Some("document")
        && text(&parts.headers, "referer")
            .and_then(app_of)
            .is_some_and(|app| app != plugin)
}

pub(super) fn held_back(caller: Caller, plugin: &str, rest: &str, parts: &Parts) -> Caller {
    let is_held =
        parts.headers.contains_key("x-begun") || is_followed_from_another_app(plugin, rest, parts);
    Caller {
        read_only: caller.read_only || (parts.method == Method::GET && is_held),
        ..caller
    }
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

#[cfg(test)]
mod tests {
    use acloud_rights::zones::TrustContext;
    use axum::http::Request;

    use super::{caller_of, held_back};

    fn is_reading(method: &str, uri: &str, headers: &[(&str, &str)]) -> bool {
        let mut request = Request::builder().method(method).uri(uri);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let (parts, ()) = request.body(()).expect("a request").into_parts();
        let rest = uri.split('?').next().unwrap_or_default();
        let rest = rest
            .trim_start_matches("/apps/mail")
            .trim_start_matches('/');
        let trust = TrustContext {
            zone_id: "admin".to_owned(),
            zone_label: "Admin".to_owned(),
            rank: 0,
            bound_by_container: false,
        };
        held_back(caller_of(1, &trust), "mail", rest, &parts).read_only
    }

    #[test]
    fn a_page_that_is_held_back_only_reads() {
        assert!(is_reading("GET", "/apps/mail/new", &[("x-begun", "held")]));
        assert!(!is_reading("GET", "/apps/mail/new", &[]));
        assert!(!is_reading("POST", "/apps/mail", &[("x-begun", "held")]));
    }

    #[test]
    fn a_tab_opened_out_of_another_app_only_reads_what_a_link_names() {
        let from = |app: &'static str| [("sec-fetch-dest", "document"), ("referer", app)];
        let letters = from("https://cloud.example/apps/letters/3");
        let own = from("https://cloud.example/apps/mail/3");
        let home = from("https://cloud.example/home");

        assert!(is_reading("GET", "/apps/mail/?compose=new", &letters));
        assert!(is_reading("GET", "/apps/mail/7", &letters));
        assert!(!is_reading("GET", "/apps/mail", &letters));
        assert!(!is_reading("GET", "/apps/mail/7", &own));
        assert!(!is_reading("GET", "/apps/mail/7", &home));
        assert!(!is_reading("GET", "/apps/mail/7", &letters[1..]));
    }
}
