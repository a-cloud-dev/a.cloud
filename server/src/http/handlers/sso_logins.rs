use std::collections::HashMap;

use acloud_core::Cloud;
use acloud_core::identity::{Denial, Provider, Resolution, SsoSession};
use laravel::auth::Auth;
use laravel::inertia;
use laravel::prelude::*;

use crate::http::Result;
#[cfg(feature = "component-runtime")]
use crate::http::middleware::settle;
use crate::identity::challenge::{self, PendingLogin, PendingSso};
use crate::identity::login::{self, Arrival, ERROR_KEY, PENDING_LINK_KEY, SignIn};
use crate::identity::oidc::{Completed, Oidc, OidcError, map_claims};
use crate::identity::vault;
use crate::support::Account;

pub fn callback_url(slug: &str) -> String {
    laravel::url::to(&format!("/auth/sso/{slug}/callback"))
}

pub async fn redirect(
    Params(slug): Params<String>,
    session: Session,
    cloud: Inject<Cloud>,
    oidc: Inject<Oidc>,
) -> Result<Response> {
    let provider = enabled(&cloud, &slug).await?;
    match oidc
        .begin(&session, &provider, &callback_url(&slug), None)
        .await
    {
        Ok(url) => Ok(inertia::location(url)?.into_response()),
        Err(error) => Ok(back_to_login(&session, error.code())),
    }
}

pub async fn callback(
    Params(slug): Params<String>,
    auth: Auth<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    oidc: Inject<Oidc>,
    request: Request,
) -> Result<Response> {
    let provider = enabled(&cloud, &slug).await?;
    let query: HashMap<String, String> =
        url::form_urlencoded::parse(request.uri().query().unwrap_or_default().as_bytes())
            .into_owned()
            .collect();
    let secret = provider
        .client_secret_sealed
        .as_deref()
        .map(vault::open)
        .transpose()?;
    let done = match oidc
        .complete(&session, &provider, secret.as_deref(), &query)
        .await
    {
        Ok(done) => done,
        Err(error) => {
            refuse(&cloud, &request, "", error.code()).await;
            return Ok(failed(&session, &error, done_target(None)));
        }
    };
    let target = done_target(done.link_user);
    let Some(claims) = map_claims(&provider, &done.issuer, &done.claims) else {
        refuse(&cloud, &request, "", "sso_untrusted").await;
        return Ok(back_to(&session, "sso_untrusted", target));
    };
    let linking = done.link_user;
    if linking.is_some() && auth.id().await? != linking {
        return Ok(back_to(&session, "sso_expired", target));
    }
    let resolution = cloud
        .identity
        .links
        .resolve(&provider, &claims, linking)
        .await?;
    #[cfg(feature = "component-runtime")]
    settle(&cloud).await?;
    match resolution {
        Resolution::SignedIn { .. } if linking.is_some() => {
            Ok(Redirect::to("/account/security").into_response())
        }
        Resolution::SignedIn { user, .. } => {
            sign_in_user(&auth, &session, &cloud, &request, &provider, &done, user.id).await
        }
        Resolution::LinkRequired { user_id } => {
            session.put(PENDING_LINK_KEY, (&provider.id, &claims, user_id));
            Ok(back_to_login(&session, "sso_link_required"))
        }
        Resolution::Denied(denial) => {
            refuse(
                &cloud,
                &request,
                claims.email.as_deref().unwrap_or_default(),
                denial_code(denial),
            )
            .await;
            Ok(back_to(&session, denial_code(denial), target))
        }
    }
}

async fn sign_in_user(
    auth: &Auth<Account>,
    session: &Session,
    cloud: &Cloud,
    request: &Request,
    provider: &Provider,
    done: &Completed,
    user_id: i64,
) -> Result<Response> {
    let credentials = cloud.users.credentials(user_id).await?;
    let account = Account::from(credentials);
    let subject = done
        .claims
        .get("sub")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let sso = SsoSession {
        provider_id: provider.id,
        issuer: done.issuer.clone(),
        subject: subject.to_owned(),
        provider_sid: done.provider_sid.clone(),
        id_token_sealed: Some(vault::seal(&done.id_token)?),
    };
    let method = format!("sso:{}", provider.slug);
    if !provider.provider_handles_second_factor
        && challenge::requires_challenge(cloud, user_id).await?
    {
        let mut pending = PendingLogin::new(user_id, false, &method);
        pending.sso = Some(PendingSso {
            provider_id: sso.provider_id,
            issuer: sso.issuer,
            subject: sso.subject,
            provider_sid: sso.provider_sid,
            id_token_sealed: sso.id_token_sealed,
        });
        challenge::hold(session, &pending);
        return Ok(Redirect::to("/login/challenge").into_response());
    }
    let arrival = Arrival::of(request);
    login::sign_in(
        auth,
        session,
        cloud,
        &arrival,
        SignIn {
            account: &account,
            method: &method,
            remember: false,
            sso: Some(sso),
        },
    )
    .await?;
    Ok(login::landing(session).into_response())
}

async fn refuse(cloud: &Cloud, request: &Request, login: &str, reason: &str) {
    login::refused(cloud, &Arrival::of(request), login, "sso", reason).await;
}

async fn enabled(cloud: &Cloud, slug: &str) -> Result<Provider> {
    let provider = cloud.identity.providers.find_by_slug(slug).await?;
    laravel::abort_unless(provider.is_enabled, 404)?;
    Ok(provider)
}

const fn done_target(link_user: Option<i64>) -> &'static str {
    if link_user.is_some() {
        "/account/security"
    } else {
        "/login"
    }
}

fn failed(session: &Session, error: &OidcError, target: &str) -> Response {
    tracing::warn!(%error, "single sign-on failed");
    back_to(session, error.code(), target)
}

fn back_to(session: &Session, code: &str, target: &str) -> Response {
    session.flash(ERROR_KEY, code);
    Redirect::to(target).into_response()
}

fn back_to_login(session: &Session, code: &str) -> Response {
    back_to(session, code, "/login")
}

const fn denial_code(denial: Denial) -> &'static str {
    match denial {
        Denial::Disabled => "sso_account_disabled",
        Denial::DomainNotAllowed => "sso_domain_not_allowed",
        Denial::GroupNotAllowed => "sso_group_not_allowed",
        Denial::NoAccount => "sso_no_account",
        Denial::EmailUnverified => "sso_email_unverified",
    }
}
