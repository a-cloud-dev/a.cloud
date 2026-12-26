use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::security_overview::EndedAccess;
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::errors::Noted;
use crate::http::{Failure, Result};
use crate::identity::login::Arrival;
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct PasswordChange {
    #[validate(required.message("required"))]
    current_password: Password,
    #[validate(required.message("required"))]
    new_password: Password,
    #[serde(default)]
    end_app_access: bool,
}

pub async fn update(
    auth: Auth<Account>,
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<PasswordChange>,
) -> Result<Response> {
    check_current(
        &cloud,
        account.user.id,
        input.current_password.as_str(),
        "currentPassword",
    )
    .await?;
    let password = input.new_password.as_str().to_owned();
    let ended = if input.end_app_access {
        cloud
            .users
            .set_password_ending_access(account.user.id, password)
            .await
            .map(Some)
    } else {
        cloud
            .users
            .set_password(account.user.id, password)
            .await
            .map(|()| None)
    }
    .map_err(|error| Failure::on_field(error, "newPassword"))?;
    let renewed = cloud.users.credentials(account.user.id).await?;
    auth.login(&Account::from(renewed)).await?;
    crate::identity::login::bind(
        &session,
        &cloud,
        &Arrival::of(input.request()),
        account.user.id,
        "password",
        None,
    )
    .await?;
    crate::identity::confirm::mark(&session);

    let mut response = Redirect::back()
        .with("status", "password-updated")
        .into_response();
    if let Some(ended) = ended {
        response.extensions_mut().insert(noted(ended));
    }
    Ok(response)
}

pub(crate) async fn check_current(
    cloud: &Cloud,
    user_id: i64,
    password: &str,
    field: &'static str,
) -> Result<()> {
    let guess = match cloud.identity.factors.guess_password(user_id).await {
        Ok(guess) => guess,
        Err(Error::Throttled) => return Err(Failure::invalid(field, "throttled")),
        Err(error) => return Err(error.into()),
    };
    match cloud.users.verify_password_of(user_id, password).await {
        Ok(_) => Ok(cloud.identity.factors.forgive(&guess).await?),
        Err(Error::Unauthorized) => Err(Failure::invalid(field, "password_incorrect")),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn noted(ended: EndedAccess) -> Noted {
    Noted {
        key: "endedAccess",
        value: format!(
            "{} app passwords, {} agent keys",
            ended.app_passwords, ended.agent_tokens
        ),
    }
}
