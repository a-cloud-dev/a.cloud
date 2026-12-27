use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;
use sqlx::PgConnection;

use super::{Secret, Secrets, checked};
use acloud_base::secret::unix_now;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

const DECLARED_KEY: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_grants g
        WHERE (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
          AND g.resource = $5 AND g.capability =
              CASE WHEN coalesce(m.manifest_json -> 'signing' -> $5 ? 'kind', false)
                  THEN 'own-signing' ELSE 'signing' END),
        coalesce(m.manifest_json -> 'signing' -> $5 ? 'kind', false)
    FROM plugin_component_live_members m
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND coalesce(m.manifest_json -> 'signing' ? $5, false)";
const HEADER: &str = r#"{"alg":"HS256","typ":"JWT"}"#;
const MAX_CLAIMS: usize = 8 * 1024;
const MAX_LIFETIME: Duration = Duration::from_secs(6 * 60 * 60);
const MIN_KEY: usize = 32;

fn invalid(reason: &str) -> CapabilityError {
    CapabilityError::Invalid(reason.to_owned())
}

pub(super) fn undeclared(name: &str) -> CapabilityError {
    CapabilityError::Invalid(format!(
        "Declare [signing.{name}] in plugin.toml to get the token itself."
    ))
}

pub(super) fn made_here(name: &str) -> CapabilityError {
    CapabilityError::Invalid(format!(
        "[signing.{name}] is a key the server makes: use it with sign and public_key."
    ))
}

pub(super) struct DeclaredKey {
    pub(super) is_granted: bool,
    pub(super) is_own: bool,
}

pub(super) fn long_enough(key: &str) -> CapabilityResult<()> {
    if key.len() >= MIN_KEY {
        Ok(())
    } else {
        Err(invalid("a signing key has at least 32 bytes"))
    }
}

fn bounded(claims: &str) -> CapabilityResult<String> {
    if claims.len() > MAX_CLAIMS {
        return Err(invalid("claims are 8 KiB at most"));
    }
    let claims: Value = serde_json::from_str(claims).map_err(|_| invalid("claims are JSON"))?;
    let expires = claims
        .get("exp")
        .and_then(Value::as_i64)
        .ok_or_else(|| invalid("a token needs `exp`"))?;
    let latest = i64::try_from(MAX_LIFETIME.as_secs()).unwrap_or_default();
    let lifetime = expires.saturating_sub(unix_now());
    if lifetime <= 0 || lifetime > latest {
        return Err(invalid("a token expires in at most 6 hours"));
    }
    Ok(claims.to_string())
}

fn signed(key: &str, claims: &str) -> CapabilityResult<String> {
    long_enough(key)?;
    let claims = bounded(claims)?;
    let content = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(HEADER),
        URL_SAFE_NO_PAD.encode(claims)
    );
    let mut mac =
        Hmac::<Sha256>::new_from_slice(key.as_bytes()).map_err(|_| CapabilityError::Unavailable)?;
    mac.update(content.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("{content}.{signature}"))
}

pub(super) async fn declared_key(
    c: &mut PgConnection,
    by: &Invocation,
    name: &str,
) -> CapabilityResult<Option<DeclaredKey>> {
    let declared: Option<(bool, bool)> = sqlx::query_as(DECLARED_KEY)
        .bind(&by.scope)
        .bind(by.generation)
        .bind(&by.plugin)
        .bind(&by.digest)
        .bind(checked(name)?)
        .fetch_optional(c)
        .await?;
    Ok(declared.map(|(is_granted, is_own)| DeclaredKey { is_granted, is_own }))
}

impl Secrets {
    pub(super) async fn declared(
        &self,
        by: &Invocation,
        name: &str,
    ) -> CapabilityResult<Option<DeclaredKey>> {
        declared_key(&mut *self.db.acquire().await?, by, name).await
    }

    async fn granted_key(&self, by: &Invocation, name: &str) -> CapabilityResult<String> {
        let declared = self.declared(by, name).await?;
        if declared.as_ref().is_some_and(|key| key.is_own) {
            return Err(made_here(name));
        }
        if !declared.is_some_and(|key| key.is_granted) {
            return Err(CapabilityError::Denied);
        }
        let key = self.open(by, name, "").await?;
        Ok(key.reveal().to_owned())
    }

    pub async fn signed_for(
        &self,
        by: &Invocation,
        (name, claims): (&str, &str),
        (host, is_entered): (&str, bool),
    ) -> CapabilityResult<Secret> {
        let key = if self.declared(by, name).await?.is_none() {
            let key = self.open(by, name, host).await?;
            key.reveal().to_owned()
        } else if is_entered {
            self.granted_key(by, name).await?
        } else {
            return Err(CapabilityError::Denied);
        };
        signed(&key, claims).map(Secret)
    }

    pub async fn sign_jwt(
        &self,
        by: &Invocation,
        name: &str,
        claims: &str,
    ) -> CapabilityResult<String> {
        if self.declared(by, name).await?.is_none() {
            return Err(undeclared(name));
        }
        let key = self.granted_key(by, name).await?;
        signed(&key, claims)
    }
}
