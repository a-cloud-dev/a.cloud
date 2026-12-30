use acloud_api::{LoginOptions, SsoButton};
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::identity::{Admission, Step};
use acloud_sso::Oidc;
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::http::{Failure, Result};
use crate::identity::challenge::{self, PendingLogin};
use crate::identity::login::{self, Arrival, DEVICE_KEY, ERROR_KEY, SignIn};
use crate::identity::{known_browser, steps, vault};
use crate::support::Account;

const LOGIN_LIMIT: Limit = Limit::per_minute(5);
const ADDRESS_LIMIT: Limit = Limit::per_minute(40);

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required.message("required"), max_length(254).message("max_length::max"))]
    login: String,
    #[validate(required.message("required"))]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create(cloud: Inject<Cloud>, session: Session) -> Result<Response> {
    if cloud.users.count().await? == 0 {
        return Ok(Redirect::to("/setup").into_response());
    }
    let sso = cloud
        .identity
        .providers
        .list_enabled()
        .await?
        .into_iter()
        .map(|provider| SsoButton {
            slug: provider.slug,
            label: provider.label,
        })
        .collect();
    let login = LoginOptions {
        sso,
        sso_only: cloud.identity.policy.is_sso_only().await?,
        error: session.get(ERROR_KEY),
    };

    Ok(inertia::render("auth/Login", props! { login }).into_response())
}

pub async fn store(
    auth: Auth<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<Login>,
) -> Result<Redirect> {
    let key = throttle(&cloud, &input).await?;
    let admission = admit(&cloud, &input).await?;

    let Some(account) = auth.validate(&input.login, &input.password).await? else {
        refuse(&cloud, &input, "credentials_invalid").await;
        return Err(Failure::invalid("login", "credentials_invalid"));
    };
    cloud.identity.guesses.forgive(&admission).await?;
    if cloud
        .identity
        .policy
        .refuses_password(account.user.is_admin)
        .await?
    {
        refuse(&cloud, &input, "sso_only").await;
        return Err(Failure::invalid("login", "sso_only"));
    }
    rate_limit::clear(&key).await?;
    if challenge::requires_challenge(&cloud, account.user.id).await? {
        let pending = PendingLogin::new(account.user.id, input.remember, "password");
        challenge::hold(&session, &cloud, &pending).await?;
        return Ok(Redirect::to("/login/challenge"));
    }
    let arrival = Arrival::of(input.request());
    let sign_in = SignIn {
        account: &account,
        method: "password",
        remember: input.remember,
        sso: None,
    };
    login::sign_in(&auth, &session, &cloud, &arrival, sign_in).await?;

    Ok(login::landing(&session, &cloud).await?)
}

async fn throttle(cloud: &Cloud, input: &ValidRequest<Login>) -> Result<String> {
    let name = cloud.identity.guesses.subject(&input.login).await?;
    let ip = input.request().ip();
    let key = format!("login:{name}|{ip}");
    let spraying = format!(
        "login-address:{}",
        acloud_base::address_key(&ip.to_string())
    );
    if rate_limit::attempt(&spraying, ADDRESS_LIMIT)
        .await?
        .is_err()
    {
        return Err(Failure::invalid("login", "login_throttled:60"));
    }
    if let Err(blocked) = rate_limit::attempt(&key, LOGIN_LIMIT).await? {
        let seconds = blocked.retry_after().as_secs().max(1);
        return Err(Failure::invalid(
            "login",
            format!("login_throttled:{seconds}"),
        ));
    }

    Ok(key)
}

async fn admit(cloud: &Cloud, input: &ValidRequest<Login>) -> Result<Admission> {
    let arrival = Arrival::of(input.request());
    let places = known_browser::places(&arrival);
    let guesses = &cloud.identity.guesses;
    match guesses.admit(&input.login, &places).await {
        Ok(admission) => Ok(admission),
        Err(Error::Throttled) => {
            guesses
                .note(&input.login, &arrival.ip, "form", "password_paused")
                .await?;
            let code = if guesses.is_familiar(&input.login, &places).await? {
                "login_throttled:3600"
            } else {
                "password_paused"
            };
            Err(Failure::invalid("login", code))
        }
        Err(error) => Err(error.into()),
    }
}

async fn refuse(cloud: &Cloud, input: &ValidRequest<Login>, reason: &str) {
    login::refused(
        cloud,
        &Arrival::of(input.request()),
        &input.login,
        "password",
        reason,
    )
    .await;
}

pub async fn destroy(
    auth: Auth<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    oidc: Inject<Oidc>,
) -> Result<Response> {
    let user_id = auth.id().await?;
    let token = session.get::<String>(DEVICE_KEY);
    steps::abandon(&session, &cloud, Step::ProviderLink).await?;
    auth.logout().await?;
    inertia::clear_history()?;
    let ended = match (user_id, token) {
        (Some(user_id), Some(token)) => cloud.identity.sessions.take(user_id, &token).await?,
        _ => None,
    };
    if let Some(url) = provider_logout(&cloud, &oidc, ended).await? {
        return Ok(inertia::location(url)?.into_response());
    }

    Ok(inertia::location("/login")?.into_response())
}

async fn provider_logout(
    cloud: &Cloud,
    oidc: &Oidc,
    ended: Option<acloud_core::identity::SessionEnd>,
) -> Result<Option<String>> {
    let Some(provider_id) = ended.as_ref().and_then(|ended| ended.provider_id) else {
        return Ok(None);
    };
    let Ok(provider) = cloud.identity.providers.find(provider_id).await else {
        return Ok(None);
    };
    let hint = ended
        .and_then(|ended| ended.id_token_sealed)
        .and_then(|sealed| vault::opened(&sealed));
    let back = laravel::url::to("/login");

    Ok(oidc
        .end_session_url(&provider, hint.as_deref(), &back)
        .await)
}
