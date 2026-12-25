use acloud_core::Cloud;
use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use super::login::{Arrival, DEVICE_KEY, bind};
use crate::support::Account;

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
    let alive = match session.get::<String>(DEVICE_KEY) {
        Some(token) => {
            cloud
                .identity
                .sessions
                .touch(account.user.id, &token)
                .await?
        }
        None => None,
    };
    if alive.is_none() {
        return end(&auth, &request).await;
    }
    if must_enroll_first(&cloud, account.user.id, &request).await? {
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
    let Some(account) = auth.user().await? else {
        return Ok(next.run(request).await);
    };
    if session.has(DEVICE_KEY) {
        return Ok(next.run(request).await);
    }
    let was_stored = request.cookie(&laravel::config().session.cookie) == Some(session.id());
    if was_stored {
        auth.logout().await?;
    } else {
        let cloud = laravel::resolve::<Cloud>().await?;
        let arrival = Arrival::of(&request);
        bind(&session, &cloud, &arrival, account.user.id, "session", None).await?;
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
