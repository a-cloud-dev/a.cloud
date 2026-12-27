mod bounded;
mod claims;
mod discovery;
mod exchange;
mod flow;
mod keys;
mod logout;
mod token;

use std::collections::HashMap;
use std::sync::Arc;

use acloud_core::identity::Provider;
use serde_json::{Map, Value};

pub use claims::{map as map_claims, parse_quota};
pub use discovery::Discovery;
pub use flow::{Completed, Pending};
pub use logout::LogoutToken;
pub use token::{LEEWAY_SECONDS, Rules, TokenError, verify as verify_token};

use self::discovery::Discoveries;
use self::keys::KeyStore;
use super::ssrf::{Guarded, NetworkPolicy};
use acloud_outbound::Refused;

#[derive(Debug, thiserror::Error)]
pub enum OidcError {
    #[error("the sign-in was cancelled")]
    Denied,
    #[error("the sign-in has expired")]
    InvalidState,
    #[error("the identity provider failed: {0}")]
    Provider(String),
    #[error("the sign-in response could not be verified: {0}")]
    Untrusted(TokenError),
    #[error("the provider is not usable: {0}")]
    Config(String),
}

impl OidcError {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Denied => "sso_denied",
            Self::InvalidState => "sso_expired",
            Self::Provider(_) => "sso_provider_error",
            Self::Untrusted(_) => "sso_untrusted",
            Self::Config(_) => "sso_misconfigured",
        }
    }
}

pub struct Oidc {
    pub(crate) http: Guarded,
    pub(crate) policy: NetworkPolicy,
    discoveries: Discoveries,
    keys: KeyStore,
    seen_logout_tokens: std::sync::Mutex<HashMap<String, std::time::Instant>>,
}

impl Oidc {
    pub fn new(policy: NetworkPolicy) -> Self {
        Self::with_key_cooldown(policy, std::time::Duration::from_secs(30))
    }

    pub fn with_key_cooldown(policy: NetworkPolicy, cooldown: std::time::Duration) -> Self {
        let http = policy.framework_client();
        Self {
            discoveries: Discoveries::new(http.clone(), policy),
            keys: KeyStore::new(http.clone(), policy, cooldown),
            http,
            policy,
            seen_logout_tokens: std::sync::Mutex::default(),
        }
    }

    pub async fn discover(&self, provider: &Provider) -> Result<Arc<Discovery>, OidcError> {
        self.discoveries.get(&provider.issuer).await
    }

    pub async fn discover_issuer(&self, issuer: &str) -> Result<Arc<Discovery>, OidcError> {
        self.discoveries.get(issuer).await
    }

    pub fn check_issuer(&self, issuer: &str) -> Result<(), Refused> {
        self.policy.policy().check(issuer).map(|_| ())
    }

    pub async fn verify_with(
        &self,
        discovery: &Discovery,
        token: &str,
        rules: &Rules<'_>,
    ) -> Result<Map<String, Value>, OidcError> {
        self.keys.verify(&discovery.jwks_uri, token, rules).await
    }

    pub(crate) fn remember_logout_token(&self, jti: &str) -> bool {
        let mut seen = self
            .seen_logout_tokens
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        seen.retain(|_, at| at.elapsed() < std::time::Duration::from_secs(600));
        seen.insert(jti.to_owned(), std::time::Instant::now())
            .is_none()
    }
}
