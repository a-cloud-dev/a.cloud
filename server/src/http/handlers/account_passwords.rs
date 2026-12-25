use acloud_base::Error;
use acloud_core::Cloud;
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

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
}

pub async fn update(
    auth: Auth<Account>,
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<PasswordChange>,
) -> Result<Redirect> {
    let guess = match cloud.identity.factors.guess_password(account.user.id).await {
        Ok(guess) => guess,
        Err(Error::Throttled) => return Err(Failure::invalid("currentPassword", "throttled")),
        Err(error) => return Err(error.into()),
    };
    match cloud
        .users
        .verify_password_of(account.user.id, input.current_password.as_str())
        .await
    {
        Ok(_) => cloud.identity.factors.forgive(&guess).await?,
        Err(Error::Unauthorized) => {
            return Err(Failure::invalid("currentPassword", "password_incorrect"));
        }
        Err(error) => return Err(error.into()),
    }
    cloud
        .users
        .set_password(account.user.id, input.new_password.as_str().to_owned())
        .await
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

    Ok(Redirect::back().with("status", "password-updated"))
}
