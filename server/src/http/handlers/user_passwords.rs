use acloud_core::Cloud;
use laravel::hash::Password;
use laravel::prelude::*;

use super::account_passwords::noted;
use crate::http::{Failure, Result};

#[laravel::input]
#[validate(authenticated)]
pub struct Reset {
    #[validate(required.message("required"))]
    password: Password,
}

pub async fn update(
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Reset>,
) -> Result<Response> {
    let ended = cloud
        .users
        .set_password_ending_access(id, input.password.as_str().to_owned())
        .await
        .map_err(|error| Failure::on_field(error, "password"))?;

    let mut response = Redirect::back().into_response();
    response.extensions_mut().insert(noted(ended));
    Ok(response)
}
