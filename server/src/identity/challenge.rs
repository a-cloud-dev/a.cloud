use acloud_base::secret::unix_now;
use acloud_core::Cloud;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

pub const PENDING_KEY: &str = "login.pending";
const LIFETIME: i64 = 600;

#[derive(Clone, Serialize, Deserialize)]
pub struct PendingLogin {
    pub user_id: i64,
    pub remember: bool,
    pub method: String,
    pub started_at: i64,
    #[serde(default)]
    pub sso: Option<PendingSso>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct PendingSso {
    pub provider_id: i64,
    pub issuer: String,
    pub subject: String,
    pub provider_sid: Option<String>,
    pub id_token_sealed: Option<String>,
}

impl PendingLogin {
    pub fn new(user_id: i64, remember: bool, method: &str) -> Self {
        Self {
            user_id,
            remember,
            method: method.to_owned(),
            started_at: unix_now(),
            sso: None,
        }
    }
}

pub fn hold(session: &Session, pending: &PendingLogin) {
    session.put(PENDING_KEY, pending);
}

pub fn current(session: &Session) -> Option<PendingLogin> {
    let pending: PendingLogin = session.get(PENDING_KEY)?;
    if unix_now() - pending.started_at > LIFETIME {
        session.forget(PENDING_KEY);
        return None;
    }
    Some(pending)
}

pub async fn requires_challenge(cloud: &Cloud, user_id: i64) -> laravel::Result<bool> {
    Ok(cloud.identity.factors.has_factor(user_id).await?)
}
