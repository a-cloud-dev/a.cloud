use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

use super::secrets::checked;
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::secret::unix_now;

const OF_NAME: &str = "SELECT sealed FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3";
const HEADER: &str = r#"{"alg":"HS256","typ":"JWT"}"#;
const MAX_CLAIMS: usize = 8 * 1024;
const MAX_LIFETIME: Duration = Duration::from_secs(6 * 60 * 60);

fn require_bounded(claims: &str) -> CapabilityResult<()> {
    let invalid = |reason: &str| CapabilityError::Invalid(reason.to_owned());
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
    Ok(())
}

impl Capabilities {
    pub async fn sign_jwt(
        &self,
        invocation: &Invocation,
        name: &str,
        claims: &str,
    ) -> CapabilityResult<String> {
        require_bounded(claims)?;
        let sealed: Option<String> = sqlx::query_scalar(OF_NAME)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(checked(name)?)
            .fetch_optional(&self.db)
            .await?;
        let secret = self
            .vault()?
            .open(&sealed.ok_or(CapabilityError::Denied)?)
            .map_err(|_| CapabilityError::Unavailable)?;
        let signed = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(HEADER),
            URL_SAFE_NO_PAD.encode(claims)
        );
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())
            .map_err(|_| CapabilityError::Unavailable)?;
        mac.update(signed.as_bytes());
        let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        Ok(format!("{signed}.{signature}"))
    }
}
