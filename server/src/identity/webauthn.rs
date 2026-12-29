use acloud_core::Cloud;
use acloud_core::identity::Step;
use acloud_core::users::User;
use laravel::session::Session;
use serde::{Deserialize, Serialize};
use url::Url;
use webauthn_rs::prelude::{
    CreationChallengeResponse, Passkey, PasskeyAuthentication, PasskeyRegistration,
    PublicKeyCredential, RegisterPublicKeyCredential, RequestChallengeResponse, Uuid, Webauthn,
    WebauthnBuilder,
};

use super::steps;
use crate::http::Failure;

#[derive(Debug, thiserror::Error)]
pub enum PasskeyFailure {
    #[error("passkeys need the application address to be a valid origin")]
    Origin,
    #[error("the passkey ceremony failed")]
    Ceremony,
}

pub fn relying_party() -> Result<Webauthn, PasskeyFailure> {
    let config = laravel::config();
    let origin = Url::parse(&config.app.url).map_err(|_| PasskeyFailure::Origin)?;
    let host = origin.host_str().ok_or(PasskeyFailure::Origin)?.to_owned();
    WebauthnBuilder::new(&host, &origin)
        .map_err(|_| PasskeyFailure::Origin)?
        .rp_name(&config.app.name)
        .build()
        .map_err(|_| PasskeyFailure::Origin)
}

pub fn failure(error: PasskeyFailure) -> Failure {
    match error {
        PasskeyFailure::Origin => Failure::invalid("passkey", "passkey_unavailable"),
        other => Failure::from(laravel::Error::new(500, other)),
    }
}

pub fn user_handle(handle: &str) -> Result<Uuid, PasskeyFailure> {
    Uuid::parse_str(handle).map_err(|_| PasskeyFailure::Ceremony)
}

pub fn parse_credentials(rows: &[acloud_core::identity::PasskeyRow]) -> Vec<Passkey> {
    rows.iter()
        .filter_map(|row| serde_json::from_str(&row.credential).ok())
        .collect()
}

pub async fn start_registration(
    user: &User,
    handle: &str,
    existing: &[Passkey],
    session: &Session,
    cloud: &Cloud,
) -> Result<CreationChallengeResponse, Failure> {
    let exclude = existing.iter().map(|key| key.cred_id().clone()).collect();
    let handle = user_handle(handle).map_err(failure)?;
    let (challenge, state) = relying_party()
        .map_err(failure)?
        .start_passkey_registration(handle, &user.username, &user.display_name, Some(exclude))
        .map_err(|_| failure(PasskeyFailure::Ceremony))?;
    steps::begin(
        session,
        cloud,
        Step::PasskeyRegistration,
        Some(user.id),
        &state,
    )
    .await?;

    Ok(challenge)
}

pub async fn finish_registration(
    credential: &RegisterPublicKeyCredential,
    user_id: i64,
    session: &Session,
    cloud: &Cloud,
) -> Result<Passkey, Failure> {
    let invalid = || Failure::invalid("passkey", "passkey_invalid");
    let state: PasskeyRegistration =
        steps::take_of(session, cloud, Step::PasskeyRegistration, user_id)
            .await?
            .ok_or_else(invalid)?;

    relying_party()
        .map_err(failure)?
        .finish_passkey_registration(credential, &state)
        .map_err(|_| invalid())
}

#[derive(Serialize, Deserialize)]
pub struct Held {
    pub user_id: i64,
    pub state: PasskeyAuthentication,
}

pub async fn start_authentication(
    step: Step,
    user_id: i64,
    keys: &[Passkey],
    session: &Session,
    cloud: &Cloud,
) -> Result<RequestChallengeResponse, Failure> {
    let (challenge, state) = relying_party()
        .map_err(failure)?
        .start_passkey_authentication(keys)
        .map_err(|_| failure(PasskeyFailure::Ceremony))?;
    let held = Some(Held { user_id, state });
    steps::begin(session, cloud, step, Some(user_id), &held).await?;

    Ok(challenge)
}

pub async fn expect_no_answer(session: &Session, cloud: &Cloud) -> Result<(), Failure> {
    Ok(steps::begin(session, cloud, Step::PasskeySignIn, None, &None::<Held>).await?)
}

pub async fn take_authentication(
    session: &Session,
    cloud: &Cloud,
    step: Step,
) -> Result<Option<Held>, Failure> {
    let held: Option<Option<Held>> = steps::take(session, cloud, step).await?;
    Ok(held.flatten())
}

pub fn finish_authentication(
    credential: &PublicKeyCredential,
    held: &Held,
    keys: &mut [Passkey],
) -> Result<Vec<u8>, PasskeyFailure> {
    let result = relying_party()?
        .finish_passkey_authentication(credential, &held.state)
        .map_err(|_| PasskeyFailure::Ceremony)?;
    for key in keys.iter_mut() {
        key.update_credential(&result);
    }

    Ok(result.cred_id().to_vec())
}

pub fn body<T: serde::de::DeserializeOwned>(
    request: &laravel::http::Request,
) -> Result<T, PasskeyFailure> {
    let bytes = request.content().ok_or(PasskeyFailure::Ceremony)?;
    serde_json::from_slice(bytes).map_err(|_| PasskeyFailure::Ceremony)
}

pub fn decoy_challenge(login: &str) -> Result<serde_json::Value, PasskeyFailure> {
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use rand::Rng as _;
    use sha2::{Digest, Sha256};

    let config = laravel::config();
    let host = Url::parse(&config.app.url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .ok_or(PasskeyFailure::Origin)?;
    let seed = format!(
        "{}\0{}",
        config.app.key.as_deref().unwrap_or_default(),
        login.to_lowercase()
    );
    let id = URL_SAFE_NO_PAD.encode(Sha256::digest(seed.as_bytes()));
    let challenge: [u8; 32] = rand::rng().random();
    let parsed: RequestChallengeResponse = serde_json::from_value(serde_json::json!({
        "publicKey": {
            "challenge": URL_SAFE_NO_PAD.encode(challenge),
            "timeout": 300_000,
            "rpId": host,
            "allowCredentials": [{ "type": "public-key", "id": id }],
            "userVerification": "required",
        }
    }))
    .map_err(|_| PasskeyFailure::Ceremony)?;

    serde_json::to_value(parsed).map_err(|_| PasskeyFailure::Ceremony)
}

pub fn serialize(key: &Passkey) -> Result<String, PasskeyFailure> {
    serde_json::to_string(key).map_err(|_| PasskeyFailure::Ceremony)
}
