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
use std::time::Duration;

use acloud_core::identity::Provider;
use serde_json::{Map, Value};

pub use claims::{map as map_claims, parse_quota};
pub use discovery::Discovery;
pub use flow::{Completed, Pending};
pub use logout::LogoutToken;
pub use token::{LEEWAY_SECONDS, Rules, TokenError, verify as verify_token};

use self::discovery::Discoveries;
use self::keys::KeyStore;
use acloud_outbound::{Client, Policy, Refused, Settings};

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
    http: Client,
    policy: Policy,
    discoveries: Discoveries,
    keys: KeyStore,
    seen_logout_tokens: std::sync::Mutex<HashMap<String, std::time::Instant>>,
}

impl Oidc {
    pub fn new(policy: Policy) -> Result<Self, OidcError> {
        Self::with_key_cooldown(policy, Duration::from_secs(30))
    }

    pub fn with_key_cooldown(policy: Policy, cooldown: Duration) -> Result<Self, OidcError> {
        let http = policy
            .client(Settings {
                agent: "a.cloud-oidc",
                timeout: Some(Duration::from_secs(10)),
                connect_timeout: Some(Duration::from_secs(5)),
                ..Settings::default()
            })
            .map_err(|error| OidcError::Config(error.to_string()))?;
        Ok(Self {
            discoveries: Discoveries::new(http.clone(), policy.clone()),
            keys: KeyStore::new(http.clone(), cooldown),
            http,
            policy,
            seen_logout_tokens: std::sync::Mutex::default(),
        })
    }

    pub async fn discover(&self, provider: &Provider) -> Result<Arc<Discovery>, OidcError> {
        self.discoveries.get(&provider.issuer).await
    }

    pub async fn discover_issuer(&self, issuer: &str) -> Result<Arc<Discovery>, OidcError> {
        self.discoveries.get(issuer).await
    }

    pub fn check_issuer(&self, issuer: &str) -> Result<(), Refused> {
        self.policy.check(issuer).map(|_| ())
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
        seen.retain(|_, at| at.elapsed() < Duration::from_secs(600));
        seen.insert(jti.to_owned(), std::time::Instant::now())
            .is_none()
    }
}
