use acloud_base::Error;
use acloud_core::Cloud;
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::basic_credentials;
use crate::support::Account;
use crate::support::ocs::Ocs;

const NEEDS_PASSWORD: &str = "You cannot request a new apppassword with an apppassword";

pub async fn show(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    request: Request,
) -> laravel::Result<Response> {
    let Some((login, secret)) = basic_credentials(&request) else {
        return Ok(ocs.failure(401, "Current user is not logged in"));
    };
    if cloud.users.verify_password(&login, &secret).await.is_err() {
        return Ok(ocs.failure(403, NEEDS_PASSWORD));
    }
    let name = request
        .header("user-agent")
        .unwrap_or("unknown client")
        .to_owned();
    let (_, apppassword) = cloud.tokens.issue(account.user.id, &name).await?;

    Ok(ocs.ok(json!({ "apppassword": apppassword })))
}

pub async fn destroy(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    request: Request,
) -> laravel::Result<Response> {
    let Some((_, secret)) = basic_credentials(&request) else {
        return Ok(ocs.failure(401, "Current user is not logged in"));
    };
    match cloud.tokens.revoke_secret(account.user.id, &secret).await {
        Ok(()) => Ok(ocs.ok(Vec::<String>::new())),
        Err(Error::NotFound) => Ok(ocs.failure(403, "Could not delete app password")),
        Err(error) => Err(error.into()),
    }
}
