use crate::identity::confirm;
use crate::support::Account;
use crate::support::by;
use acloud_core::Cloud;
use acloud_core::users::PasswordBy;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use super::account_passwords::noted;
use crate::http::{Failure, Result};

#[laravel::input]
#[validate(authenticated)]
pub struct Reset {
    #[validate(required.message("required"))]
    password: Password,
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,

    Params(id): Params<i64>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<Reset>,
) -> Result<Response> {
    confirm::require(&session)?;
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let ended = cloud
        .users
        .change_password(
            id,
            input.password.as_str().to_owned(),
            PasswordBy::Administrator(&operator.by(&cloud)),
        )
        .await
        .map_err(|error| Failure::on_field(error, "password"))?;

    let mut response = Redirect::back().into_response();
    response.extensions_mut().insert(noted(ended));
    Ok(response)
}
