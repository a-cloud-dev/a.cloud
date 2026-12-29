use acloud_core::Cloud;
use acloud_core::identity::{SsoSession, Step};
use laravel::auth::Auth;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::login::{Arrival, SignIn, landing, sign_in};
use super::steps;
use crate::http::Result;
use crate::support::Account;

#[derive(Clone, Serialize, Deserialize)]
pub struct PendingLogin {
    pub user_id: i64,
    pub remember: bool,
    pub method: String,
    pub sso: Option<PendingSso>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct PendingSso {
    pub provider_id: i64,
    pub issuer: String,
    pub subject: String,
    pub provider_sid: Option<String>,
    pub id_token_sealed: Option<String>,
}

impl PendingLogin {
    pub fn new(user_id: i64, remember: bool, method: &str) -> Self {
        Self {
            user_id,
            remember,
            method: method.to_owned(),
            sso: None,
        }
    }
}

pub struct Proven<'a> {
    pub user_id: i64,
    pub factor: &'a str,
}

pub async fn hold(
    session: &Session,
    cloud: &Cloud,
    pending: &PendingLogin,
) -> acloud_base::Result<()> {
    steps::begin(
        session,
        cloud,
        Step::SecondFactor,
        Some(pending.user_id),
        pending,
    )
    .await
}

pub async fn current(
    session: &Session,
    cloud: &Cloud,
) -> acloud_base::Result<Option<PendingLogin>> {
    steps::current(session, cloud, Step::SecondFactor).await
}

pub async fn complete(
    auth: &Auth<Account>,
    session: &Session,
    cloud: &Cloud,
    arrival: &Arrival,
    proven: Proven<'_>,
) -> Result<Redirect> {
    let taken: Option<PendingLogin> =
        steps::take_of(session, cloud, Step::SecondFactor, proven.user_id).await?;
    let Some(pending) = taken else {
        return Ok(Redirect::to("/login"));
    };
    let account = Account::from(cloud.users.credentials(pending.user_id).await?);
    let method = format!("{}+{}", pending.method, proven.factor);
    let sign = SignIn {
        account: &account,
        method: &method,
        remember: pending.remember,
        sso: pending.sso.map(|held| SsoSession {
            provider_id: held.provider_id,
            issuer: held.issuer,
            subject: held.subject,
            provider_sid: held.provider_sid,
            id_token_sealed: held.id_token_sealed,
        }),
    };
    sign_in(auth, session, cloud, arrival, sign).await?;

    Ok(landing(session, cloud).await?)
}

pub async fn requires_challenge(cloud: &Cloud, user_id: i64) -> laravel::Result<bool> {
    Ok(cloud.identity.factors.has_factor(user_id).await?)
}
