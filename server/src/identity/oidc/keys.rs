use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use jsonwebtoken::jwk::JwkSet;
use serde_json::{Map, Value};

use super::token::{Rules, TokenError, verify};
use super::{OidcError, bounded};
use crate::identity::ssrf::{Guarded, NetworkPolicy};

const KEY_LIFETIME: Duration = Duration::from_secs(600);

struct Cached {
    keys: Arc<JwkSet>,
    fetched: Instant,
}

pub struct KeyStore {
    http: Guarded,
    policy: NetworkPolicy,
    cooldown: Duration,
    cache: Mutex<HashMap<String, Cached>>,
}

impl KeyStore {
    pub fn new(http: Guarded, policy: NetworkPolicy, cooldown: Duration) -> Self {
        Self {
            http,
            policy,
            cooldown,
            cache: Mutex::default(),
        }
    }

    pub async fn verify(
        &self,
        jwks_uri: &str,
        token: &str,
        rules: &Rules<'_>,
    ) -> Result<Map<String, Value>, OidcError> {
        let keys = self.keys(jwks_uri, false).await?;
        match verify(token, &keys, rules) {
            Err(TokenError::UnknownKey(_)) => {
                let refreshed = self.keys(jwks_uri, true).await?;
                verify(token, &refreshed, rules).map_err(OidcError::Untrusted)
            }
            other => other.map_err(OidcError::Untrusted),
        }
    }

    async fn keys(&self, jwks_uri: &str, rotate: bool) -> Result<Arc<JwkSet>, OidcError> {
        if let Some(keys) = self.cached(jwks_uri, rotate) {
            return Ok(keys);
        }
        self.policy
            .policy()
            .check(jwks_uri)
            .map_err(|error| OidcError::Provider(error.to_string()))?;
        let response = self
            .http
            .get(jwks_uri)
            .map_err(|error| OidcError::Provider(error.to_string()))?
            .accept_json()
            .stream()
            .await
            .map_err(|error| {
                OidcError::Provider(format!("the key set could not be fetched: {error}"))
            })?;
        let response = bounded::read(response, "the key set").await?;
        if !response.successful() {
            return Err(OidcError::Provider(
                "the key set could not be fetched".to_owned(),
            ));
        }
        let set: JwkSet = response
            .json()
            .map_err(|_| OidcError::Provider("the key set is not valid JSON".to_owned()))?;
        let keys = Arc::new(set);
        self.cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(
                jwks_uri.to_owned(),
                Cached {
                    keys: Arc::clone(&keys),
                    fetched: Instant::now(),
                },
            );
        Ok(keys)
    }

    fn cached(&self, jwks_uri: &str, rotate: bool) -> Option<Arc<JwkSet>> {
        let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = cache.get(jwks_uri)?;
        let age = entry.fetched.elapsed();
        let usable = if rotate {
            age < self.cooldown
        } else {
            age < KEY_LIFETIME
        };
        usable.then(|| Arc::clone(&entry.keys))
    }
}
