use acloud_api::ChallengeView;
use acloud_core::Cloud;
use laravel::auth::Auth;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::http::{Failure, Result};
use crate::identity::challenge::{self, PENDING_KEY, PendingLogin};
use crate::identity::login::{Arrival, SignIn, sign_in};
use crate::identity::{totp, vault};
use crate::support::Account;

const CHALLENGE_LIMIT: Limit = Limit::per_minute(10);

#[laravel::input]
#[validate(anyone)]
pub struct CodeInput {
    #[validate(required.message("required"), max_length(64).message("max_length::max"))]
    pub code: String,
}

pub async fn show(session: Session, cloud: Inject<Cloud>) -> Result<Response> {
    let Some(pending) = challenge::current(&session) else {
        return Ok(Redirect::to("/login").into_response());
    };
    let has_totp = cloud
        .identity
        .factors
        .totp(pending.user_id)
        .await?
        .is_some_and(|state| state.is_confirmed);
    let has_passkey = !cloud
        .identity
        .passkeys
        .list(pending.user_id)
        .await?
        .is_empty();
    let challenge = ChallengeView {
        has_totp,
        has_passkey,
    };

    Ok(inertia::render("auth/Challenge", props! { challenge }).into_response())
}

pub async fn store(
    auth: Auth<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<CodeInput>,
) -> Result<Redirect> {
    let Some(pending) = challenge::current(&session) else {
        return Ok(Redirect::to("/login"));
    };
    let key = format!("challenge:{}|{}", pending.user_id, input.request().ip());
    if rate_limit::attempt(&key, CHALLENGE_LIMIT).await?.is_err() {
        return Err(Failure::invalid("code", "throttled"));
    }
    let guess = match cloud
        .identity
        .factors
        .guess(pending.user_id, &input.request().ip().to_string())
        .await
    {
        Ok(guess) => guess,
        Err(acloud_base::Error::Throttled) => {
            refuse(&cloud, &input, pending.user_id, "throttled").await;
            return Err(Failure::invalid("code", "throttled"));
        }
        Err(error) => return Err(error.into()),
    };
    if !code_is_valid(&cloud, pending.user_id, &input.code).await? {
        refuse(&cloud, &input, pending.user_id, "code_invalid").await;
        return Err(Failure::invalid("code", "code_invalid"));
    }
    cloud.identity.factors.forgive(&guess).await?;
    complete(&auth, &session, &cloud, &input, &pending, "totp").await
}

async fn refuse(cloud: &Cloud, input: &ValidRequest<CodeInput>, user_id: i64, reason: &str) {
    if let Ok(user) = cloud.users.find(user_id).await {
        let arrival = Arrival::of(input.request());
        crate::identity::login::refused(cloud, &arrival, &user.username, "totp", reason).await;
    }
}

pub async fn complete(
    auth: &Auth<Account>,
    session: &Session,
    cloud: &Cloud,
    input: &ValidRequest<CodeInput>,
    pending: &PendingLogin,
    factor: &str,
) -> Result<Redirect> {
    session.forget(PENDING_KEY);
    let account = Account::from(cloud.users.credentials(pending.user_id).await?);
    let method = format!("{}+{factor}", pending.method);
    let sign = SignIn {
        account: &account,
        method: &method,
        remember: pending.remember,
        sso: pending
            .sso
            .as_ref()
            .map(|held| acloud_core::identity::SsoSession {
                provider_id: held.provider_id,
                issuer: held.issuer.clone(),
                subject: held.subject.clone(),
                provider_sid: held.provider_sid.clone(),
                id_token_sealed: held.id_token_sealed.clone(),
            }),
    };
    sign_in(auth, session, cloud, &Arrival::of(input.request()), sign).await?;

    Ok(crate::identity::login::landing(session))
}

pub async fn code_is_valid(cloud: &Cloud, user_id: i64, code: &str) -> laravel::Result<bool> {
    if totp::digits_of(code).is_some() {
        return totp_is_valid(cloud, user_id, code).await;
    }
    match cloud.identity.factors.use_recovery(user_id, code).await {
        Ok(()) => Ok(true),
        Err(acloud_base::Error::Unauthorized) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

async fn totp_is_valid(cloud: &Cloud, user_id: i64, code: &str) -> laravel::Result<bool> {
    let Some(state) = cloud.identity.factors.totp(user_id).await? else {
        return Ok(false);
    };
    if !state.is_confirmed {
        return Ok(false);
    }
    let user = cloud.users.find(user_id).await?;
    let secret = vault::open(&state.sealed_secret)?;
    let Ok(clock) = totp::totp(&secret, &laravel::config().app.name, &user.username) else {
        return Ok(false);
    };
    let now = u64::try_from(acloud_base::secret::unix_now()).unwrap_or_default();
    let Some(step) = totp::matching_step(&clock, code, now) else {
        return Ok(false);
    };

    Ok(cloud.identity.factors.claim_step(user_id, step).await?)
}
