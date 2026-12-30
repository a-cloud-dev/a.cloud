use std::collections::HashMap;

use acloud_base::secret::{random_token, unix_now};
use acloud_outbound::Client;
use acloud_people::identity::{Provider, SsoClaims};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use url::Url;

use super::exchange::{CodeGrant, redeem, userinfo};
use super::token::{LEEWAY_SECONDS, Rules};
use super::{Discovery, Oidc, OidcError, claims};

const STATE_LENGTH: usize = 40;
const VERIFIER_LENGTH: usize = 64;

#[derive(Serialize, Deserialize)]
pub struct Pending {
    pub provider_id: i64,
    pub state: String,
    pub nonce: String,
    pub verifier: String,
    pub redirect_uri: String,
    pub link_user: Option<i64>,
}

pub struct Completed {
    claims: Map<String, Value>,
    is_complete: bool,
    pub issuer: String,
    pub id_token: String,
    pub provider_sid: Option<String>,
    pub link_user: Option<i64>,
}

impl Completed {
    pub fn claims_for(&self, provider: &Provider) -> Option<SsoClaims> {
        claims::map(provider, &self.issuer, (&self.claims, self.is_complete))
    }
}

impl Oidc {
    pub async fn begin(
        &self,
        provider: &Provider,
        redirect_uri: &str,
        link_user: Option<i64>,
    ) -> Result<(String, Pending), OidcError> {
        let discovery = self.discover(provider).await?;
        let pending = Pending {
            provider_id: provider.id,
            state: random_token(STATE_LENGTH),
            nonce: random_token(STATE_LENGTH),
            verifier: random_token(VERIFIER_LENGTH),
            redirect_uri: redirect_uri.to_owned(),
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
        Ok((url.into(), pending))
    }

    pub async fn complete(
        &self,
        pending: Option<Pending>,
        provider: &Provider,
        secret: Option<&str>,
        query: &HashMap<String, String>,
    ) -> Result<Completed, OidcError> {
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
        let is_complete = match tokens.access_token.as_deref() {
            Some(access) => {
                self.supplement(&discovery, provider, access, &mut verified)
                    .await?
            }
            None => true,
        };
        let provider_sid = verified
            .get("sid")
            .and_then(Value::as_str)
            .map(str::to_owned);
        Ok(Completed {
            claims: verified,
            is_complete,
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
    ) -> Result<bool, OidcError> {
        let lacks_what_counts = lacks(verified, what_counts(provider));
        if !lacks_what_counts && !lacks(verified, what_is_shown(provider)) {
            return Ok(true);
        }
        match user_info(&self.http, discovery, access, verified).await {
            Ok(extra) => {
                for (name, value) in extra {
                    verified.entry(name).or_insert(value);
                }
                Ok(true)
            }
            Err(error) if lacks_what_counts => Err(error),
            Err(error) => {
                tracing::warn!(provider = provider.id, %error, "signed in without title and department");
                Ok(false)
            }
        }
    }
}

async fn user_info(
    http: &Client,
    discovery: &Discovery,
    access: &str,
    verified: &Map<String, Value>,
) -> Result<Map<String, Value>, OidcError> {
    let extra = userinfo(http, discovery, access).await?;
    if extra.get("sub") == verified.get("sub") {
        return Ok(extra);
    }
    Err(OidcError::Provider(
        "the user info belongs to another subject".to_owned(),
    ))
}

fn what_counts(provider: &Provider) -> [Option<&str>; 4] {
    [
        Some(provider.claim_email.as_str()),
        provider.claim_groups.as_deref(),
        provider.claim_admin.as_deref(),
        provider.claim_quota.as_deref(),
    ]
}

fn what_is_shown(provider: &Provider) -> [Option<&str>; 2] {
    [
        provider.claim_title.as_deref(),
        provider.claim_department.as_deref(),
    ]
}

fn lacks<const N: usize>(verified: &Map<String, Value>, wanted: [Option<&str>; N]) -> bool {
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
    if matches && pending.provider_id == provider.id {
        Ok(pending)
    } else {
        Err(OidcError::InvalidState)
    }
}

#[cfg(test)]
mod tests {
    use acloud_outbound::Policy;
    use serde_json::json;

    use super::*;

    #[tokio::test]
    async fn a_sign_in_waits_for_rights_but_not_for_a_job_title() {
        let oidc = Oidc::new(Policy::chosen_by_an_administrator()).expect("a client");
        let nobody = "http://127.0.0.1:9";
        let discovery: Discovery = serde_json::from_value(json!({
            "issuer": nobody,
            "authorization_endpoint": nobody,
            "token_endpoint": nobody,
            "jwks_uri": nobody,
            "userinfo_endpoint": nobody,
        }))
        .expect("a discovery");
        let provider = crate::tests::provider();
        let told = async |claims: Value| {
            let mut claims = claims.as_object().cloned().expect("claims");
            let asked = oidc.supplement(&discovery, &provider, "x", &mut claims);
            asked.await
        };

        let all = json!({"sub": "ann", "email": "ann@example.test", "job": "Cook"});
        assert!(matches!(told(all).await, Ok(true)));
        let without_a_title = json!({"sub": "ann", "email": "ann@example.test"});
        assert!(matches!(told(without_a_title).await, Ok(false)));
        let without_an_address = json!({"sub": "ann", "job": "Cook"});
        assert!(told(without_an_address).await.is_err());
    }
}
