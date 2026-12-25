use acloud_core::Cloud;
use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use super::login::{Arrival, DEVICE_KEY, bind};
use crate::support::Account;

fn is_page_visit(request: &Request) -> bool {
    let fetched = |name: &str| request.header(name);
    let (Some(mode), Some(destination)) = (fetched("sec-fetch-mode"), fetched("sec-fetch-dest"))
    else {
        return true;
    };
    request.header("x-inertia").is_some() || (mode == "navigate" && destination == "document")
}

#[middleware]
pub async fn guests_only_visit_pages(
    auth: Auth<Account>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let is_behind_a_page =
        request.method() == laravel::http::Method::GET && !is_page_visit(&request);
    if is_behind_a_page && auth.user().await?.is_none() {
        return Err(laravel::abort(401));
    }
    Ok(next.run(request).await)
}

#[middleware]
pub async fn bound_session(
    auth: Auth<Account>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let Some(account) = auth.user().await? else {
        return Ok(next.run(request).await);
    };
    let cloud = laravel::resolve::<Cloud>().await?;
    match session.get::<String>(DEVICE_KEY) {
        Some(token) => {
            let alive = cloud
                .identity
                .sessions
                .touch(account.user.id, &token)
                .await?;
            if alive.is_none() {
                return end(&auth, &request).await;
            }
        }
        None => {
            let arrival = Arrival::of(&request);
            bind(&session, &cloud, &arrival, account.user.id, "session", None).await?;
        }
    }
    if must_enroll_first(&cloud, account.user.id, &request).await? {
        return enroll_first(&request);
    }
    Ok(next.run(request).await)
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
    if request.method() == laravel::http::Method::GET {
        return Ok(Redirect::to("/account/security").into_response());
    }
    Err(laravel::abort(403))
}

async fn end(auth: &Auth<Account>, request: &Request) -> laravel::Result<Response> {
    auth.logout().await?;
    if request.wants_json() || request.ajax() {
        return Err(laravel::abort(401));
    }
    Ok(Redirect::to("/login").into_response())
}
