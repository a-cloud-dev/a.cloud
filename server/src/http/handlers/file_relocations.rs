use acloud_core::Cloud;
use laravel::prelude::*;

use crate::http::{Failure, Result};
use crate::support::{Account, drive};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    #[validate(required.message("required"), min_value(1).message("min_value::min"))]
    parent_id: i64,
    #[validate(required.message("required"), max_length(255).message("max_length::max"))]
    name: String,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(destination): Valid<Destination>,
) -> Result<Redirect> {
    let to = (destination.parent_id, destination.name.as_str());
    drive::move_to(&cloud, account.user.id, id, to)
        .await
        .map_err(|error| Failure::on_field(error, "name"))?;

    Ok(Redirect::back())
}
