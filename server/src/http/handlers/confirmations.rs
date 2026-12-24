use acloud_core::Cloud;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;
use webauthn_rs::prelude::RequestChallengeResponse;

use super::passkey_logins::verify;
use super::second_factors::code_is_valid;
use crate::http::{Failure, Result};
use crate::identity::{confirm, webauthn};
use crate::support::Account;

const CONFIRM_LIMIT: Limit = Limit::per_minute(5);

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Confirmation {
    current_password: Option<Password>,
    code: Option<String>,
}

async fn throttled(account: &Account, ip: std::net::IpAddr) -> Result<()> {
    let key = format!("confirm:{}|{ip}", account.user.id);
    if rate_limit::attempt(&key, CONFIRM_LIMIT).await?.is_err() {
        return Err(Failure::invalid("confirmation", "throttled"));
    }
    Ok(())
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<Confirmation>,
) -> Result<Response> {
    throttled(&account, input.request().ip()).await?;
    let user = &account.user;
    let proven = match (&input.current_password, &input.code) {
        (Some(password), _) => {
            let guess = match cloud.identity.factors.guess_password(user.id).await {
                Ok(guess) => guess,
                Err(acloud_core::Error::Throttled) => {
                    return Err(Failure::invalid("confirmation", "throttled"));
                }
                Err(error) => return Err(error.into()),
            };
            let valid = cloud
                .users
                .verify_password_of(user.id, password.as_str())
                .await
                .is_ok();
            if valid {
                cloud.identity.factors.forgive(&guess).await?;
            }
            valid
        }
        (None, Some(code)) => {
            let guess = cloud
                .identity
                .factors
                .guess(user.id, &input.request().ip().to_string())
                .await?;
            let valid = code_is_valid(&cloud, user.id, code).await?;
            if valid {
                cloud.identity.factors.forgive(&guess).await?;
            }
            valid
        }
        (None, None) => false,
    };
    if !proven {
        return Err(Failure::invalid("confirmation", "confirmation_invalid"));
    }
    confirm::mark(&session);

    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn passkey_options(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Json<RequestChallengeResponse>> {
    throttled(&account, request.ip()).await?;
    let rows = cloud.identity.passkeys.list(account.user.id).await?;
    let keys = webauthn::parse_credentials(&rows);
    if keys.is_empty() {
        return Err(Failure::invalid("passkey", "passkey_unavailable"));
    }
    let challenge = webauthn::start_authentication(account.user.id, &keys, &session)
        .map_err(webauthn::failure)?;

    Ok(Json(challenge))
}

pub async fn passkey_finish(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Response> {
    verify(&session, &cloud, account.user.id, &request).await?;
    confirm::mark(&session);

    Ok(StatusCode::NO_CONTENT.into_response())
}
