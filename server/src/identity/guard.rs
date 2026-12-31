use acloud_base::Error;
use acloud_core::Cloud;
use laravel::auth::Auth;
use laravel::http::header::{HeaderName, HeaderValue, SET_COOKIE};
use laravel::http::{Method, Next, Request, Response, StatusCode, middleware};
use laravel::prelude::*;

use super::known_browser;
use super::login::{Arrival, DEVICE_KEY, bind_remembered};
use crate::services::signed_in;
use crate::support::Account;

const RELOAD_HEADER: &str = "x-page-reload";
const PURPOSE: HeaderName = HeaderName::from_static("purpose");
const STREAMS: [&str; 2] = ["/news/stream", "/apps/{plugin}/watch/{viewer}/{about}"];
const ENDED: &str = "sign_in_ended";
const XSRF_COOKIE: &str = "XSRF-TOKEN";

#[derive(Clone, Copy)]
struct KeepsItsCookies;

fn is_asked_by_a_page(request: &Request) -> bool {
    if *request.method() == Method::GET && request.header(RELOAD_HEADER).is_some() {
        return true;
    }
    if request.header("x-inertia").is_some() {
        return *request.method() != Method::GET;
    }
    let fetched = |name: &str| request.header(name);
    match (fetched("sec-fetch-mode"), fetched("sec-fetch-dest")) {
        (Some(mode), Some(destination)) => mode != "navigate" || destination != "document",
        _ => fetched("accept").is_some_and(is_never_a_page),
    }
}

fn is_never_a_page(accepted: &str) -> bool {
    ["text/event-stream", "application/json", "image/"]
        .iter()
        .any(|kind| accepted.starts_with(kind))
}

#[middleware]
pub async fn only_pages_are_led_back_to(mut request: Request, next: Next) -> Response {
    let is_stream = request
        .current_route()
        .is_some_and(|route| STREAMS.contains(&route.uri()));
    if *request.method() == Method::GET && (is_stream || is_asked_by_a_page(&request)) {
        request
            .headers_mut()
            .insert(PURPOSE, HeaderValue::from_static("prefetch"));
    }
    next.run(request).await
}

#[middleware]
pub async fn guests_only_visit_pages(
    auth: Auth<Account>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if is_asked_by_a_page(&request) && auth.user().await?.is_none() {
        return Err(laravel::abort(401));
    }
    Ok(next.run(request).await)
}

#[middleware]
pub async fn refusals_keep_the_cookies(request: Request, next: Next) -> laravel::Result<Response> {
    let mut response = next.run(request).await;
    if response.extensions().get::<KeepsItsCookies>().is_none() {
        return Ok(response);
    }
    let session = laravel::config().session.cookie.clone();
    let is_ours = |cookie: &[u8]| {
        [session.as_str(), XSRF_COOKIE].iter().any(|name| {
            cookie
                .strip_prefix(name.as_bytes())
                .is_some_and(|rest| rest.starts_with(b"="))
        })
    };
    let headers = response.headers_mut();
    let kept: Vec<_> = headers
        .get_all(SET_COOKIE)
        .iter()
        .filter(|cookie| !is_ours(cookie.as_bytes()))
        .cloned()
        .collect();
    headers.remove(SET_COOKIE);
    for cookie in kept {
        headers.append(SET_COOKIE, cookie);
    }
    Ok(response)
}

fn end(session: &Session, is_asked_by_a_page: bool) -> laravel::Result<()> {
    if !is_asked_by_a_page {
        return session.invalidate();
    }
    let token = session.token();
    session.flush();
    session.put("_token", token);
    session.put(ENDED, true);
    Ok(())
}

#[middleware]
pub async fn enrolled(
    auth: Auth<Account>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let Some(user_id) = auth.id().await? else {
        return Ok(next.run(request).await);
    };
    let cloud = laravel::resolve::<Cloud>().await?;
    if must_enroll_first(&cloud, user_id, &request).await? {
        return enroll_first(&request);
    }
    Ok(next.run(request).await)
}

#[middleware]
pub async fn every_sign_in_is_listed(
    auth: Auth<Account>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let cloud = laravel::resolve::<Cloud>().await?;
    let is_asked_by_a_page = is_asked_by_a_page(&request);
    let person = match session.get::<String>(DEVICE_KEY) {
        Some(token) => {
            let listed = cloud.identity.sessions.listed(&token).await?;
            if listed.is_none() {
                end(&session, is_asked_by_a_page)?;
            }
            listed.map(|listed| listed.person)
        }
        None => {
            if session.has(ENDED) {
                end(&session, is_asked_by_a_page)?;
            }
            None
        }
    };
    let owner = person.as_ref().map(|person| person.user.id);
    let Some(account) = signed_in(&auth, person).await? else {
        let mut response = next.run(request).await;
        if is_asked_by_a_page && response.status() == StatusCode::UNAUTHORIZED {
            response.extensions_mut().insert(KeepsItsCookies);
        }
        return Ok(known_browser::hand_out(&session, response));
    };
    if owner != Some(account.user.id) && !list(&session, &cloud, &request, &account).await? {
        auth.logout().await?;
    }
    let response = next.run(request).await;
    Ok(known_browser::hand_out(&session, response))
}

async fn list(
    session: &Session,
    cloud: &Cloud,
    request: &Request,
    account: &Account,
) -> laravel::Result<bool> {
    let was_stored = request.cookie(&laravel::config().session.cookie) == Some(session.id());
    if was_stored {
        return Ok(false);
    }
    match bind_remembered(session, cloud, &Arrival::of(request), account).await {
        Ok(()) => Ok(true),
        Err(Error::Unauthorized) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

async fn must_enroll_first(
    cloud: &Cloud,
    user_id: i64,
    request: &Request,
) -> laravel::Result<bool> {
    let path = request.path();
    let exempt = path.starts_with("/account/security")
        || path == "/logout"
        || path.starts_with("/account/password");
    Ok(!exempt && cloud.identity.policy.must_enroll(user_id).await?)
}

fn enroll_first(request: &Request) -> laravel::Result<Response> {
    if request.method() == Method::GET {
        return Ok(Redirect::to("/account/security").into_response());
    }
    Err(laravel::abort(403))
}
