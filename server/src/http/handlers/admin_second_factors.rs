use crate::support::Account;
use crate::support::by::Operator;
use acloud_core::Cloud;
use laravel::prelude::*;

use crate::http::Result;

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let operator = Operator::arrived(&account, &request);
    cloud.users.find(id).await?;
    cloud
        .identity
        .factors
        .reset_all(&operator.by(&cloud), id)
        .await?;

    Ok(Redirect::back())
}
