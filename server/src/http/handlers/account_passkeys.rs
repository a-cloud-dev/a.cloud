use acloud_core::Cloud;
use laravel::auth::Auth;
use laravel::prelude::*;
use serde::Deserialize;
use webauthn_rs::prelude::{CreationChallengeResponse, RegisterPublicKeyCredential};

use crate::http::{Failure, Result};
use crate::identity::login::{self, Arrival, DEVICE_KEY};
use crate::identity::{confirm, webauthn};
use crate::support::Account;

#[derive(Deserialize)]
struct NewPasskey {
    name: String,
    credential: RegisterPublicKeyCredential,
}

pub async fn options(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Json<CreationChallengeResponse>> {
    confirm::require(&session)?;
    let user = &account.user;
    let rows = cloud.identity.passkeys.list(user.id).await?;
    let handle = cloud.identity.passkeys.handle(user.id).await?;
    let challenge = webauthn::start_registration(
        user,
        &handle,
        &webauthn::parse_credentials(&rows),
        &session,
        &cloud,
    )
    .await?;

    Ok(Json(challenge))
}

pub async fn store(
    auth: Auth<Account>,
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    confirm::require(&session)?;
    let body: NewPasskey =
        webauthn::body(&request).map_err(|_| Failure::invalid("passkey", "passkey_invalid"))?;
    let key =
        webauthn::finish_registration(&body.credential, account.user.id, &session, &cloud).await?;
    let stored = webauthn::serialize(&key).map_err(|error| laravel::Error::new(500, error))?;
    cloud
        .identity
        .passkeys
        .add_staying(
            account.user.id,
            key.cred_id(),
            &body.name,
            &stored,
            session.get::<String>(DEVICE_KEY).as_deref(),
        )
        .await
        .map_err(|error| Failure::on_field(error, "passkey"))?;
    login::renew(
        &auth,
        &session,
        &cloud,
        &Arrival::of(&request),
        account.user.id,
    )
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    confirm::require(&session)?;
    cloud.identity.passkeys.remove(account.user.id, id).await?;

    Ok(Redirect::back())
}
