use acloud_base::audit::Outcome;
use acloud_core::Cloud;
use acloud_core::identity::{NewLoginSession, SsoClaims, SsoSession, Step};
use laravel::auth::{Auth, Authenticatable};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::identity::audit::{Actor, Object, record};
use crate::identity::steps;
use crate::support::Account;

pub const DEVICE_KEY: &str = "device";
pub const ERROR_KEY: &str = "sso_error";

pub struct Arrival {
    pub ip: String,
    pub user_agent: String,
}

impl Arrival {
    pub fn of(request: &Request) -> Self {
        Self {
            ip: request.ip().to_string(),
            user_agent: request.header("user-agent").unwrap_or_default().to_owned(),
        }
    }
}

pub struct SignIn<'a> {
    pub account: &'a Account,
    pub method: &'a str,
    pub remember: bool,
    pub sso: Option<SsoSession>,
}

pub async fn sign_in(
    auth: &Auth<Account>,
    session: &Session,
    cloud: &Cloud,
    arrival: &Arrival,
    sign_in: SignIn<'_>,
) -> laravel::Result<()> {
    let user = &sign_in.account.user;
    forget_foreign_link(session, cloud, user.id).await?;
    auth.login(sign_in.account)
        .remember(sign_in.remember)
        .await?;
    bind(
        session,
        cloud,
        arrival,
        user.id,
        sign_in.method,
        sign_in.sso,
    )
    .await?;
    let actor = Actor::known(user.id, &user.username);
    let object = Object::user(user.id, &user.username);
    let details = [("method", sign_in.method)];
    record(
        cloud,
        arrival,
        actor,
        "auth.login",
        Outcome::Ok,
        object,
        &details,
    )
    .await;
    notice_new_device(cloud, arrival, user.id).await;
    super::confirm::mark(session);

    Ok(())
}

pub async fn renew(
    auth: &Auth<Account>,
    session: &Session,
    cloud: &Cloud,
    arrival: &Arrival,
    user_id: i64,
) -> laravel::Result<()> {
    let renewed = cloud.users.credentials(user_id).await?;
    auth.login(&Account::from(renewed)).await?;
    bind(session, cloud, arrival, user_id, "session", None).await?;
    super::confirm::mark(session);

    Ok(())
}

#[derive(Serialize, Deserialize)]
pub struct PendingLink {
    pub provider_id: i64,
    pub claims: SsoClaims,
    pub user_id: i64,
}

async fn forget_foreign_link(
    session: &Session,
    cloud: &Cloud,
    user_id: i64,
) -> acloud_base::Result<()> {
    let pending: Option<PendingLink> = steps::current(session, cloud, Step::ProviderLink).await?;
    if pending.is_some_and(|link| link.user_id != user_id) {
        steps::abandon(session, cloud, Step::ProviderLink).await?;
    }
    Ok(())
}

async fn notice_new_device(cloud: &Cloud, arrival: &Arrival, user_id: i64) {
    let is_new = cloud
        .identity
        .devices
        .is_new(user_id, &arrival.user_agent)
        .await;
    if is_new.unwrap_or(false) {
        let message = serde_json::json!({
            "userAgent": arrival.user_agent.chars().take(200).collect::<String>(),
            "address": arrival.ip,
        })
        .to_string();
        if let Err(error) = cloud
            .identity
            .notices
            .create(user_id, "new_device", &message)
            .await
        {
            tracing::error!(%error, "the new device notice could not be stored");
        }
    }
}

pub async fn refused(cloud: &Cloud, arrival: &Arrival, login: &str, method: &str, reason: &str) {
    let known = cloud
        .users
        .credentials_for_login(login)
        .await
        .ok()
        .flatten();
    let (actor, object) = match &known {
        Some(found) => (
            Actor::known(found.user.id, &found.user.username),
            Object::user(found.user.id, &found.user.username),
        ),
        None => (Actor::unknown(), Object::none()),
    };
    let details = [("method", method), ("reason", reason)];
    record(
        cloud,
        arrival,
        actor,
        "auth.login",
        Outcome::Fail,
        object,
        &details,
    )
    .await;
}

pub async fn bind(
    session: &Session,
    cloud: &Cloud,
    arrival: &Arrival,
    user_id: i64,
    method: &str,
    sso: Option<SsoSession>,
) -> laravel::Result<()> {
    let token = cloud
        .identity
        .sessions
        .create(NewLoginSession {
            user_id,
            method: method.to_owned(),
            ip: arrival.ip.clone(),
            user_agent: arrival.user_agent.clone(),
            sso,
        })
        .await?;
    session.put(DEVICE_KEY, token);
    Ok(())
}

pub async fn bind_remembered(
    session: &Session,
    cloud: &Cloud,
    arrival: &Arrival,
    account: &Account,
) -> acloud_base::Result<()> {
    let sessions = &cloud.identity.sessions;
    let new = NewLoginSession {
        user_id: account.user.id,
        method: "session".to_owned(),
        ip: arrival.ip.clone(),
        user_agent: arrival.user_agent.clone(),
        sso: None,
    };
    let token = match account.remember_token() {
        Some(remembered) => sessions.create_remembered(new, remembered).await?,
        None => sessions.create(new).await?,
    };
    session.put(DEVICE_KEY, token);
    Ok(())
}

pub async fn landing(session: &Session, cloud: &Cloud) -> acloud_base::Result<Redirect> {
    let link: Option<PendingLink> = steps::current(session, cloud, Step::ProviderLink).await?;
    if link.is_some() {
        return Ok(Redirect::to("/account/sso/confirm"));
    }
    Ok(Redirect::intended(
        crate::http::handlers::folders::index,
        (),
    ))
}
