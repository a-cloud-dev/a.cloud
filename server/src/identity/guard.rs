use acloud_base::Error;
use acloud_core::Cloud;
use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use super::login::{Arrival, DEVICE_KEY, bind_remembered};
use crate::support::Account;

const RELOAD_HEADER: &str = "x-page-reload";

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
    let keeps_the_page = if request.method() == laravel::http::Method::GET {
        !is_page_visit(&request) || request.header(RELOAD_HEADER).is_some()
    } else {
        request.header("x-inertia").is_some()
    };
    if keeps_the_page && auth.user().await?.is_none() {
        return Err(laravel::abort(401));
    }
    Ok(next.run(request).await)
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
    let owner = match session.get::<String>(DEVICE_KEY) {
        Some(token) => {
            let listed = cloud.identity.sessions.listed(&token).await?;
            if listed.is_none() {
                session.invalidate()?;
            }
            listed.map(|listed| listed.user_id)
        }
        None => None,
    };
    let Some(account) = auth.user().await? else {
        return Ok(next.run(request).await);
    };
    if owner != Some(account.user.id) && !list(&session, &cloud, &request, &account).await? {
        auth.logout().await?;
    }
    Ok(next.run(request).await)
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
    if request.method() == laravel::http::Method::GET {
        return Ok(Redirect::to("/account/security").into_response());
    }
    Err(laravel::abort(403))
}
