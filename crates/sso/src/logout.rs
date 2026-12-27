use acloud_base::secret::unix_now;
use acloud_people::identity::Provider;
use serde_json::Value;
use url::Url;

use super::token::{LEEWAY_SECONDS, Rules};
use super::{Oidc, OidcError, TokenError};

const LOGOUT_EVENT: &str = "http://schemas.openid.net/event/backchannel-logout";

pub struct LogoutToken {
    pub issuer: String,
    pub subject: Option<String>,
    pub session_id: Option<String>,
}

impl Oidc {
    pub async fn end_session_url(
        &self,
        provider: &Provider,
        id_token_hint: Option<&str>,
        return_to: &str,
    ) -> Option<String> {
        let discovery = self.discover(provider).await.ok()?;
        let endpoint = discovery.end_session_endpoint.as_deref()?;
        let mut url = Url::parse(endpoint).ok()?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("client_id", &provider.client_id);
            query.append_pair("post_logout_redirect_uri", return_to);
            if let Some(hint) = id_token_hint {
                query.append_pair("id_token_hint", hint);
            }
        }
        Some(url.into())
    }

    pub async fn verify_logout_token(
        &self,
        provider: &Provider,
        token: &str,
    ) -> Result<LogoutToken, OidcError> {
        let discovery = self.discover(provider).await?;
        let rules = Rules {
            issuer: &discovery.issuer,
            audience: &provider.client_id,
            nonce: None,
            required: &["iat", "jti"],
            now: u64::try_from(unix_now()).unwrap_or_default(),
            leeway: LEEWAY_SECONDS,
        };
        let claims = self.verify_with(&discovery, token, &rules).await?;
        let has_event = claims
            .get("events")
            .and_then(|events| events.get(LOGOUT_EVENT))
            .is_some_and(Value::is_object);
        let subject = claims.get("sub").and_then(Value::as_str).map(str::to_owned);
        let session_id = claims.get("sid").and_then(Value::as_str).map(str::to_owned);
        let jti = claims
            .get("jti")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !has_event
            || claims.contains_key("nonce")
            || (subject.is_none() && session_id.is_none())
            || jti.is_empty()
        {
            return Err(OidcError::Untrusted(TokenError::Malformed));
        }
        if !self.remember_logout_token(jti) {
            return Err(OidcError::Untrusted(TokenError::Malformed));
        }
        Ok(LogoutToken {
            issuer: discovery.issuer.clone(),
            subject,
            session_id,
        })
    }
}
