use acloud_api::ConfirmationMethods;
use acloud_core::Cloud;
use acloud_core::identity::Step;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;
use webauthn_rs::prelude::RequestChallengeResponse;

use super::passkey_logins::{options_for, verify};
use super::second_factors::code_is_valid;
use crate::http::{Failure, Result};
use crate::identity::confirm;
use crate::support::Account;

const CONFIRM_LIMIT: Limit = Limit::per_minute(5);

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Confirmation {
    current_password: Option<Password>,
    code: Option<String>,
}

async fn may_use_password(cloud: &Cloud, account: &Account) -> Result<bool> {
    let user = &account.user;
    let policy = &cloud.identity.policy;
    Ok(!policy.refuses_password(user.is_admin).await?
        && cloud.identity.links.has_password(user.id).await?)
}

async fn throttled(account: &Account, ip: std::net::IpAddr) -> Result<()> {
    let key = format!("confirm:{}|{ip}", account.user.id);
    if rate_limit::attempt(&key, CONFIRM_LIMIT).await?.is_err() {
        return Err(Failure::invalid("confirmation", "throttled"));
    }
    Ok(())
}

pub async fn methods(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Json<ConfirmationMethods>> {
    let id = account.user.id;
    let factors = &cloud.identity.factors;
    let has_authenticator = factors.totp(id).await?.is_some_and(|t| t.is_confirmed);
    Ok(Json(ConfirmationMethods {
        password: may_use_password(&cloud, &account).await?,
        code: has_authenticator || factors.recovery_remaining(id).await? > 0,
        passkey: !cloud.identity.passkeys.list(id).await?.is_empty(),
        fresh: confirm::is_fresh(&session),
    }))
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
                Err(acloud_base::Error::Throttled) => {
                    return Err(Failure::invalid("confirmation", "throttled"));
                }
                Err(error) => return Err(error.into()),
            };
            let valid = may_use_password(&cloud, &account).await?
                && cloud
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

    options_for(Step::PasskeyConfirmation, account.user.id, &session, &cloud).await
}

pub async fn passkey_finish(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Response> {
    verify(
        Step::PasskeyConfirmation,
        &session,
        &cloud,
        account.user.id,
        &request,
    )
    .await?;
    confirm::mark(&session);

    Ok(StatusCode::NO_CONTENT.into_response())
}
