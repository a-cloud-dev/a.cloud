use acloud_api::{RecoveryCodes, TotpSetup};
use acloud_core::Cloud;
use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use super::second_factors::CodeInput;
use crate::http::{Failure, Result};
use crate::identity::login::{self, Arrival, DEVICE_KEY};
use crate::identity::{confirm, totp, vault};
use crate::support::Account;

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Json<TotpSetup>> {
    confirm::require(&session)?;
    let user = &account.user;
    if cloud
        .identity
        .factors
        .totp(user.id)
        .await?
        .is_some_and(|state| state.is_confirmed)
    {
        return Err(Failure::invalid("totp", "already_enrolled"));
    }
    let secret = totp::new_secret();
    cloud
        .identity
        .factors
        .begin_totp(user.id, &vault::seal(&secret)?)
        .await?;
    let enrollment = totp::enrollment(&secret, &laravel::config().app.name, &user.username)
        .map_err(|error| laravel::Error::new(500, error))?;

    Ok(Json(TotpSetup {
        secret: enrollment.secret,
        otpauth_url: enrollment.otpauth_url,
        qr_data_uri: enrollment.qr_data_uri,
    }))
}

pub async fn update(
    auth: Auth<Account>,
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<CodeInput>,
) -> Result<Json<RecoveryCodes>> {
    let user = &account.user;
    let Some(state) = cloud.identity.factors.totp(user.id).await? else {
        return Err(Failure::invalid("code", "not_started"));
    };
    let guess = match cloud
        .identity
        .factors
        .guess(user.id, &input.request().ip().to_string())
        .await
    {
        Ok(guess) => guess,
        Err(acloud_base::Error::Throttled) => return Err(Failure::invalid("code", "throttled")),
        Err(error) => return Err(error.into()),
    };
    let secret = vault::open(&state.sealed_secret)?;
    let clock = totp::totp(&secret, &laravel::config().app.name, &user.username)
        .map_err(|error| laravel::Error::new(500, error))?;
    let now = u64::try_from(acloud_base::secret::unix_now()).unwrap_or_default();
    let Some(step) = totp::matching_step(&clock, &input.code, now) else {
        return Err(Failure::invalid("code", "code_invalid"));
    };
    cloud.identity.factors.forgive(&guess).await?;
    let codes = cloud
        .identity
        .factors
        .confirm_totp_staying(user.id, step, session.get::<String>(DEVICE_KEY).as_deref())
        .await
        .map_err(|error| Failure::on_field(error, "code"))?;
    login::renew(
        &auth,
        &session,
        &cloud,
        &Arrival::of(input.request()),
        user.id,
    )
    .await?;

    Ok(Json(RecoveryCodes { codes }))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    confirm::require(&session)?;
    cloud.identity.factors.remove_totp(account.user.id).await?;

    Ok(Redirect::back())
}

pub async fn regenerate(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Json<RecoveryCodes>> {
    confirm::require(&session)?;
    let codes = cloud
        .identity
        .factors
        .regenerate_recovery(account.user.id)
        .await
        .map_err(|error| Failure::on_field(error, "recovery"))?;

    Ok(Json(RecoveryCodes { codes }))
}
