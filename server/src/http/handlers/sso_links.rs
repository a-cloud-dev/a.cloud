use acloud_api::SsoConfirmView;
use acloud_core::Cloud;
use acloud_core::identity::Step;
use acloud_sso::Oidc;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use super::sso_logins::begin;
use crate::http::Result;
use crate::identity::confirm;
use crate::identity::login::PendingLink;
use crate::identity::steps;
use crate::support::Account;

pub async fn create(
    Authenticated(account): Authenticated<Account>,
    Params(slug): Params<String>,
    session: Session,
    cloud: Inject<Cloud>,
    oidc: Inject<Oidc>,
) -> Result<Response> {
    confirm::require(&session)?;
    let provider = cloud.identity.providers.find_by_slug(&slug).await?;
    laravel::abort_unless(provider.is_enabled, 404)?;
    let url = begin(&session, &cloud, &oidc, &provider, Some(account.user.id))
        .await?
        .map_err(|error| laravel::abort_with(502, error.to_string()))?;

    Ok(inertia::location(url)?.into_response())
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Response> {
    let pending = steps::current(&session, &cloud, Step::ProviderLink).await?;
    let Some(PendingLink {
        provider_id,
        claims,
        user_id,
    }) = pending
    else {
        return Ok(Redirect::to("/account/security").into_response());
    };
    if user_id != account.user.id {
        steps::abandon(&session, &cloud, Step::ProviderLink).await?;
        return Ok(Redirect::to("/account/security").into_response());
    }
    let provider = cloud.identity.providers.find(provider_id).await?;
    let link = SsoConfirmView {
        provider: provider.label,
        email: claims.email,
    };

    Ok(inertia::render("account/ConfirmSso", props! { link }).into_response())
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    confirm::require(&session)?;
    let pending = steps::take(&session, &cloud, Step::ProviderLink).await?;
    let Some(PendingLink {
        provider_id,
        claims,
        user_id,
    }) = pending
    else {
        return Ok(Redirect::to("/account/security"));
    };
    if user_id != account.user.id {
        return Ok(Redirect::to("/account/security"));
    }
    let provider = cloud.identity.providers.find(provider_id).await?;
    cloud
        .identity
        .links
        .resolve(&provider, &claims, Some(account.user.id))
        .await?;

    Ok(Redirect::to("/account/security"))
}

pub async fn cancel(
    Authenticated(_account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    steps::abandon(&session, &cloud, Step::ProviderLink).await?;
    Ok(Redirect::to("/account/security"))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    confirm::require(&session)?;
    cloud.identity.links.unlink(account.user.id, id).await?;

    Ok(Redirect::back())
}
