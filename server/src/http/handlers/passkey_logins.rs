use acloud_core::Cloud;
use acloud_core::identity::Step;
use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;
use webauthn_rs::prelude::{PublicKeyCredential, RequestChallengeResponse};

use crate::http::{Failure, Result};
use crate::identity::challenge::{self, Proven};
use crate::identity::login::{Arrival, SignIn, landing, sign_in};
use crate::identity::webauthn;
use crate::support::Account;

const OPTIONS_LIMIT: Limit = Limit::per_minute(10);

#[laravel::input]
#[validate(anyone)]
pub struct LoginName {
    #[validate(required.message("required"), max_length(254).message("max_length::max"))]
    login: String,
}

pub async fn challenge_options(
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Json<RequestChallengeResponse>> {
    let Some(pending) = challenge::current(&session, &cloud).await? else {
        return Err(Failure::invalid("passkey", "passkey_unavailable"));
    };

    options_for(Step::PasskeySecondFactor, pending.user_id, &session, &cloud).await
}

pub async fn challenge_finish(
    auth: Auth<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let Some(pending) = challenge::current(&session, &cloud).await? else {
        return Ok(Redirect::to("/login"));
    };
    if let Err(error) = verify(
        Step::PasskeySecondFactor,
        &session,
        &cloud,
        pending.user_id,
        &request,
    )
    .await
    {
        refuse(&cloud, &request, pending.user_id).await;
        return Err(error);
    }
    let arrival = Arrival::of(&request);
    let proven = Proven {
        user_id: pending.user_id,
        factor: "passkey",
    };
    challenge::complete(&auth, &session, &cloud, &arrival, proven).await
}

pub async fn login_options(
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<LoginName>,
) -> Result<Json<serde_json::Value>> {
    let key = format!(
        "passkey:{}|{}",
        input.login.to_lowercase(),
        input.request().ip()
    );
    if rate_limit::attempt(&key, OPTIONS_LIMIT).await?.is_err() {
        return Err(Failure::invalid("login", "throttled"));
    }
    let decoy = async || {
        webauthn::expect_no_answer(&session, &cloud).await?;
        webauthn::decoy_challenge(&input.login)
            .map(Json)
            .map_err(webauthn::failure)
    };
    let user = cloud
        .users
        .credentials_for_login(&input.login)
        .await?
        .map(|credentials| credentials.user);
    let Some(user) = user.filter(|user| !user.is_disabled) else {
        return decoy().await;
    };
    if cloud
        .identity
        .policy
        .refuses_password(user.is_admin)
        .await?
    {
        return decoy().await;
    }
    let rows = cloud.identity.passkeys.list(user.id).await?;
    let keys = webauthn::parse_credentials(&rows);
    if keys.is_empty() {
        return decoy().await;
    }
    let challenge =
        webauthn::start_authentication(Step::PasskeySignIn, user.id, &keys, &session, &cloud)
            .await?;
    let value = serde_json::to_value(challenge).map_err(|error| laravel::Error::new(500, error))?;

    Ok(Json(value))
}

pub async fn login_finish(
    auth: Auth<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let Some(held) = webauthn::take_authentication(&session, &cloud, Step::PasskeySignIn).await?
    else {
        return Err(invalid());
    };
    let held_user = held.user_id;
    if let Err(error) = answered(&held, &cloud, &request).await {
        refuse(&cloud, &request, held_user).await;
        return Err(error);
    }
    let account = Account::from(cloud.users.credentials(held_user).await?);
    let sign = SignIn {
        account: &account,
        method: "passkey",
        remember: false,
        sso: None,
    };
    sign_in(&auth, &session, &cloud, &Arrival::of(&request), sign).await?;

    Ok(landing(&session, &cloud).await?)
}

async fn refuse(cloud: &Cloud, request: &Request, user_id: i64) {
    if let Ok(user) = cloud.users.find(user_id).await {
        crate::identity::login::refused(
            cloud,
            &Arrival::of(request),
            &user.username,
            "passkey",
            "passkey_invalid",
        )
        .await;
    }
}

pub(super) async fn options_for(
    step: Step,
    user_id: i64,
    session: &Session,
    cloud: &Cloud,
) -> Result<Json<RequestChallengeResponse>> {
    let rows = cloud.identity.passkeys.list(user_id).await?;
    let keys = webauthn::parse_credentials(&rows);
    if keys.is_empty() {
        return Err(Failure::invalid("passkey", "passkey_unavailable"));
    }
    let challenge = webauthn::start_authentication(step, user_id, &keys, session, cloud).await?;

    Ok(Json(challenge))
}

pub(super) async fn verify(
    step: Step,
    session: &Session,
    cloud: &Cloud,
    user_id: i64,
    request: &Request,
) -> Result<()> {
    let held = webauthn::take_authentication(session, cloud, step)
        .await?
        .filter(|held| held.user_id == user_id)
        .ok_or_else(invalid)?;
    answered(&held, cloud, request).await
}

fn invalid() -> Failure {
    Failure::invalid("passkey", "passkey_invalid")
}

async fn answered(held: &webauthn::Held, cloud: &Cloud, request: &Request) -> Result<()> {
    let user_id = held.user_id;
    let credential: PublicKeyCredential = webauthn::body(request).map_err(|_| invalid())?;
    let rows = cloud.identity.passkeys.list(user_id).await?;
    let mut keys = webauthn::parse_credentials(&rows);
    let used =
        webauthn::finish_authentication(&credential, held, &mut keys).map_err(|_| invalid())?;
    let key = keys
        .iter()
        .find(|key| *key.cred_id() == used)
        .ok_or_else(invalid)?;
    let stored = webauthn::serialize(key).map_err(|error| laravel::Error::new(500, error))?;
    cloud
        .identity
        .passkeys
        .record_use(user_id, &used, &stored)
        .await?;

    Ok(())
}
