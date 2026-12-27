use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::{OidcError, bounded};
use crate::identity::ssrf::{Guarded, NetworkPolicy};

const LIFETIME: Duration = Duration::from_secs(3600);
const WELL_KNOWN: &str = "/.well-known/openid-configuration";

#[derive(Clone, Debug, Deserialize)]
pub struct Discovery {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub jwks_uri: String,
    #[serde(default)]
    pub userinfo_endpoint: Option<String>,
    #[serde(default)]
    pub end_session_endpoint: Option<String>,
    #[serde(default)]
    pub token_endpoint_auth_methods_supported: Vec<String>,
    #[serde(default)]
    pub code_challenge_methods_supported: Vec<String>,
    #[serde(default)]
    pub response_types_supported: Vec<String>,
}

pub struct Discoveries {
    http: Guarded,
    policy: NetworkPolicy,
    cache: Mutex<HashMap<String, (Instant, Arc<Discovery>)>>,
}

impl Discoveries {
    pub fn new(http: Guarded, policy: NetworkPolicy) -> Self {
        Self {
            http,
            policy,
            cache: Mutex::default(),
        }
    }

    pub async fn get(&self, issuer: &str) -> Result<Arc<Discovery>, OidcError> {
        if let Some(found) = self.cached(issuer) {
            return Ok(found);
        }
        let fresh = Arc::new(self.fetch(issuer).await?);
        self.cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(issuer.to_owned(), (Instant::now(), Arc::clone(&fresh)));
        Ok(fresh)
    }

    fn cached(&self, issuer: &str) -> Option<Arc<Discovery>> {
        let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        cache
            .get(issuer)
            .filter(|(since, _)| since.elapsed() < LIFETIME)
            .map(|(_, found)| Arc::clone(found))
    }

    async fn fetch(&self, issuer: &str) -> Result<Discovery, OidcError> {
        self.policy
            .policy()
            .check(issuer)
            .map_err(|error| OidcError::Config(format!("the issuer: {error}")))?;
        let url = format!("{}{WELL_KNOWN}", issuer.trim_end_matches('/'));
        let response = self
            .http
            .get(&url)
            .map_err(|error| OidcError::Config(format!("the issuer: {error}")))?
            .accept_json()
            .stream()
            .await
            .map_err(|error| OidcError::Provider(format!("discovery failed: {error}")))?;
        let response = bounded::read(response, "the discovery document").await?;
        if !response.successful() {
            return Err(OidcError::Provider(format!(
                "discovery failed with HTTP {}",
                response.status()
            )));
        }
        let document: Discovery = response
            .json()
            .map_err(|_| OidcError::Provider("the discovery document is not valid".to_owned()))?;
        self.validated(issuer, document)
    }

    fn validated(&self, issuer: &str, document: Discovery) -> Result<Discovery, OidcError> {
        if document.issuer != issuer {
            return Err(OidcError::Config(
                "the discovery document names a different issuer".to_owned(),
            ));
        }
        let endpoints = [
            Some(&document.authorization_endpoint),
            Some(&document.token_endpoint),
            Some(&document.jwks_uri),
            document.userinfo_endpoint.as_ref(),
            document.end_session_endpoint.as_ref(),
        ];
        for endpoint in endpoints.into_iter().flatten() {
            self.policy.policy().check(endpoint).map_err(|error| {
                OidcError::Config(format!("an endpoint of the provider: {error}"))
            })?;
        }
        let code_flow = document.response_types_supported.is_empty()
            || document
                .response_types_supported
                .iter()
                .any(|kind| kind == "code");
        let pkce = document.code_challenge_methods_supported.is_empty()
            || document
                .code_challenge_methods_supported
                .iter()
                .any(|m| m == "S256");
        if !code_flow || !pkce {
            return Err(OidcError::Config(
                "the provider needs to support the code flow with PKCE (S256)".to_owned(),
            ));
        }
        Ok(document)
    }
}
