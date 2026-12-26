use std::fmt;
use std::sync::Arc;

use acloud_store::SecretVault;
use serde_json::json;

use super::signing::{long_enough, made_here, undeclared};
use super::work::Effect;
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};

const HAS: &str = "SELECT EXISTS (SELECT 1 FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3)
    OR EXISTS (SELECT 1 FROM plugin_keys
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3)";
const COUNT_OTHERS: &str = "SELECT count(*) FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name <> $3";
const SEALED: &str = "SELECT sealed FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3 AND host = $4";
const DECLARED_HOST: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_live_members m
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND (coalesce(m.manifest_json -> 'capabilities' -> 'http' ? $5, false)
        OR EXISTS (SELECT 1 FROM plugin_servers v
            JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
              AND g.capability = 'acloud:platform/servers' AND g.resource = ''
            WHERE v.tenant = $6 AND v.plugin_id = m.plugin_id
              AND $5 = CASE v.port WHEN 443 THEN v.host ELSE v.host || ':' || v.port END
              AND coalesce(m.manifest_json -> 'servers' ? v.need, false))))";

const MAX_NAME: usize = 64;
const MAX_VALUE: usize = 4096;
const MAX_SECRETS: i64 = 200;

pub struct Secret(pub(super) String);

impl Secret {
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

pub(super) fn checked(name: &str) -> CapabilityResult<&str> {
    let is_named = !name.is_empty()
        && name.len() <= MAX_NAME
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_-.:".contains(&byte)
        });
    if is_named {
        Ok(name)
    } else {
        Err(CapabilityError::Invalid(
            "a secret is named with a-z 0-9 _ - . : and at most 64 of them".into(),
        ))
    }
}

pub(super) fn checked_value(value: &str) -> CapabilityResult<&str> {
    let is_one_line =
        !value.is_empty() && value.len() <= MAX_VALUE && !value.chars().any(char::is_control);
    if is_one_line {
        Ok(value)
    } else {
        Err(CapabilityError::Invalid(
            "a secret is one line of at most 4096 bytes".into(),
        ))
    }
}

pub(super) fn removal(name: &str) -> CapabilityResult<Effect> {
    let name = checked(name)?.to_owned();
    Ok(Effect::new(
        "secret-remove",
        "secret",
        Some(name),
        json!({}),
    ))
}

impl Capabilities {
    pub fn with_vault(self, vault: Arc<dyn SecretVault>) -> Self {
        Self {
            vault: Some(vault),
            ..self
        }
    }

    pub(super) fn seal_secret(&self, value: &str) -> CapabilityResult<String> {
        self.vault()?
            .seal(checked_value(value)?)
            .map_err(|_| CapabilityError::Unavailable)
    }

    pub(super) fn vault(&self) -> CapabilityResult<&dyn SecretVault> {
        self.vault.as_deref().ok_or(CapabilityError::Unavailable)
    }

    pub(super) async fn sealed_secret(
        &self,
        invocation: &Invocation,
        (name, value, host): (&str, &str, &str),
        pending: usize,
    ) -> CapabilityResult<Effect> {
        let name = checked(name)?;
        let value = checked_value(value)?;
        self.require_place(invocation, (name, value, host)).await?;
        let others: i64 = sqlx::query_scalar(COUNT_OTHERS)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(name)
            .fetch_one(&self.db)
            .await?;
        if others.saturating_add(i64::try_from(pending).unwrap_or(i64::MAX)) >= MAX_SECRETS {
            return Err(CapabilityError::Limit("200 secrets at most".into()));
        }
        let sealed = self
            .vault()?
            .seal(value)
            .map_err(|_| CapabilityError::Unavailable)?;
        let payload = json!({ "sealed": sealed, "host": host });
        let key = Some(name.to_owned());
        Ok(Effect::new("secret-set", "secret", key, payload))
    }

    async fn require_place(
        &self,
        invocation: &Invocation,
        (name, value, host): (&str, &str, &str),
    ) -> CapabilityResult<()> {
        let signing = self.signing_key(invocation, name).await?;
        if signing.as_ref().is_some_and(|key| key.is_own) {
            return Err(made_here(name));
        }
        if host.is_empty() {
            signing.ok_or_else(|| undeclared(name))?;
            return long_enough(value);
        }
        if signing.is_some() {
            return Err(CapabilityError::Invalid(
                "a signing key has no server: set it without one".into(),
            ));
        }
        let is_declared: bool = sqlx::query_scalar(DECLARED_HOST)
            .bind(&invocation.scope)
            .bind(invocation.generation)
            .bind(&invocation.plugin)
            .bind(&invocation.digest)
            .bind(host)
            .bind(&invocation.tenant)
            .fetch_one(&self.db)
            .await?;
        if is_declared {
            Ok(())
        } else {
            Err(CapabilityError::Invalid(
                "a secret belongs to a server of this plugin".into(),
            ))
        }
    }

    pub async fn has_secret(&self, invocation: &Invocation, name: &str) -> CapabilityResult<bool> {
        Ok(sqlx::query_scalar(HAS)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(checked(name)?)
            .fetch_one(&self.db)
            .await?)
    }

    pub async fn secret_for_host(
        &self,
        invocation: &Invocation,
        name: &str,
        host: &str,
    ) -> CapabilityResult<Secret> {
        let sealed: Option<String> = sqlx::query_scalar(SEALED)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(checked(name)?)
            .bind(host)
            .fetch_optional(&self.db)
            .await?;
        let sealed = sealed.ok_or(CapabilityError::Denied)?;
        self.vault()?
            .open(&sealed)
            .map(Secret)
            .map_err(|_| CapabilityError::Unavailable)
    }
}

pub(super) fn unsealed(vault: &dyn SecretVault, sealed: &str) -> CapabilityResult<String> {
    vault.open(sealed).map_err(|_| CapabilityError::Unavailable)
}
