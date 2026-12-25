use std::collections::HashMap;

use acloud_base::secret::{random_token, unix_now};
use acloud_core::identity::Provider;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::session::Session;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use url::Url;

use super::exchange::{CodeGrant, redeem, userinfo};
use super::token::{LEEWAY_SECONDS, Rules};
use super::{Discovery, Oidc, OidcError, claims};

pub const PENDING_KEY: &str = "oidc.pending";
const PENDING_LIFETIME: i64 = 600;
const STATE_LENGTH: usize = 40;
const VERIFIER_LENGTH: usize = 64;

#[derive(Serialize, Deserialize)]
pub struct Pending {
    pub provider_id: i64,
    pub state: String,
    pub nonce: String,
    pub verifier: String,
    pub redirect_uri: String,
    pub started_at: i64,
    pub link_user: Option<i64>,
}

pub struct Completed {
    pub claims: Map<String, Value>,
    pub issuer: String,
    pub id_token: String,
    pub provider_sid: Option<String>,
    pub link_user: Option<i64>,
}

impl Oidc {
    pub async fn begin(
        &self,
        session: &Session,
        provider: &Provider,
        redirect_uri: &str,
        link_user: Option<i64>,
    ) -> Result<String, OidcError> {
        let discovery = self.discover(provider).await?;
        let pending = Pending {
            provider_id: provider.id,
            state: random_token(STATE_LENGTH),
            nonce: random_token(STATE_LENGTH),
            verifier: random_token(VERIFIER_LENGTH),
            redirect_uri: redirect_uri.to_owned(),
            started_at: unix_now(),
            link_user,
        };
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(pending.verifier.as_bytes()));
        let mut url = Url::parse(&discovery.authorization_endpoint)
            .map_err(|_| OidcError::Config("the authorization endpoint is invalid".to_owned()))?;
        url.query_pairs_mut()
            .append_pair("client_id", &provider.client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", &provider.scopes)
            .append_pair("state", &pending.state)
            .append_pair("nonce", &pending.nonce)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
        session.put(PENDING_KEY, &pending);
        Ok(url.into())
    }

    pub async fn complete(
        &self,
        session: &Session,
        provider: &Provider,
        secret: Option<&str>,
        query: &HashMap<String, String>,
    ) -> Result<Completed, OidcError> {
        let pending: Option<Pending> = session.pull(PENDING_KEY);
        if let Some(error) = query.get("error") {
            return Err(if error == "access_denied" {
                OidcError::Denied
            } else {
                OidcError::Provider(error.clone())
            });
        }
        let pending = checked(pending, provider, query)?;
        let code = query.get("code").ok_or(OidcError::InvalidState)?;
        let discovery = self.discover(provider).await?;
        let grant = CodeGrant {
            client_id: &provider.client_id,
            secret,
            code,
            redirect_uri: &pending.redirect_uri,
            verifier: &pending.verifier,
        };
        let tokens = redeem(&self.http, &discovery, &grant).await?;
        let id_token = tokens
            .id_token
            .ok_or_else(|| OidcError::Provider("the provider sent no ID token".to_owned()))?;
        let rules = Rules {
            issuer: &discovery.issuer,
            audience: &provider.client_id,
            nonce: Some(&pending.nonce),
            required: &["iat"],
            now: u64::try_from(unix_now()).unwrap_or_default(),
            leeway: LEEWAY_SECONDS,
        };
        let mut verified = self.verify_with(&discovery, &id_token, &rules).await?;
        if let Some(access) = tokens.access_token.as_deref() {
            self.supplement(&discovery, provider, access, &mut verified)
                .await?;
        }
        let provider_sid = verified
            .get("sid")
            .and_then(Value::as_str)
            .map(str::to_owned);
        Ok(Completed {
            claims: verified,
            issuer: discovery.issuer.clone(),
            id_token,
            provider_sid,
            link_user: pending.link_user,
        })
    }

    async fn supplement(
        &self,
        discovery: &Discovery,
        provider: &Provider,
        access: &str,
        verified: &mut Map<String, Value>,
    ) -> Result<(), OidcError> {
        if !lacks_configured_claims(provider, verified) {
            return Ok(());
        }
        let extra = userinfo(&self.http, discovery, access).await?;
        let same_subject = extra.get("sub") == verified.get("sub");
        if !same_subject {
            return Err(OidcError::Provider(
                "the user info belongs to another subject".to_owned(),
            ));
        }
        for (name, value) in extra {
            verified.entry(name).or_insert(value);
        }
        Ok(())
    }
}

fn lacks_configured_claims(provider: &Provider, verified: &Map<String, Value>) -> bool {
    let wanted = [
        Some(provider.claim_email.as_str()),
        provider.claim_groups.as_deref(),
        provider.claim_admin.as_deref(),
        provider.claim_quota.as_deref(),
    ];
    wanted
        .into_iter()
        .flatten()
        .any(|claim| claims::lookup(verified, claim).is_none())
}

fn checked(
    pending: Option<Pending>,
    provider: &Provider,
    query: &HashMap<String, String>,
) -> Result<Pending, OidcError> {
    let pending = pending.ok_or(OidcError::InvalidState)?;
    let state = query.get("state").map_or(&[][..], |state| state.as_bytes());
    let matches = bool::from(state.ct_eq(pending.state.as_bytes()));
    let fresh = unix_now() - pending.started_at <= PENDING_LIFETIME;
    if matches && fresh && pending.provider_id == provider.id {
        Ok(pending)
    } else {
        Err(OidcError::InvalidState)
    }
}
