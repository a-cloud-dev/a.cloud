use acloud_base::{Db, set_settings, settings};
use sqlx::PgPool;

use crate::Result;

const SSO_ONLY_KEY: &str = "sso_only";
const POLICY_KEY: &str = "two_factor_policy";

#[derive(Clone)]
pub struct Policy {
    db: PgPool,
}

impl Policy {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn is_sso_only(&self) -> Result<bool> {
        Ok(self.stored(SSO_ONLY_KEY).await?.as_deref() == Some("true"))
    }

    pub async fn set_sso_only(&self, enabled: bool) -> Result<()> {
        if enabled && !self.has_emergency_admin().await? {
            return Err(crate::Error::invalid(
                "ssoOnly",
                "keep at least one active administrator with a password for emergency sign-in",
            ));
        }
        self.store(SSO_ONLY_KEY, if enabled { "true" } else { "false" })
            .await
    }

    pub async fn refuses_password(&self, is_admin: bool) -> Result<bool> {
        Ok(!is_admin && self.is_sso_only().await?)
    }

    async fn stored(&self, key: &str) -> Result<Option<String>> {
        let mut conn = self.db.acquire().await?;
        Ok(settings(&mut conn, &[key]).await?.remove(key))
    }

    async fn store(&self, key: &str, value: &str) -> Result<()> {
        let mut tx = Db::new(self.db.clone()).begin();
        set_settings(&mut tx, &[(key, Some(value))]).await?;
        tx.commit().await
    }

    pub async fn has_emergency_admin(&self) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM users WHERE is_admin AND NOT is_disabled AND password <> $1)",
        )
        .bind(crate::users::NO_PASSWORD)
        .fetch_one(&self.db)
        .await?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TwoFactorPolicy {
    Off,
    Optional,
    Admins,
    All,
}

impl TwoFactorPolicy {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Optional => "optional",
            Self::Admins => "admins",
            Self::All => "all",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => Some(Self::Off),
            "optional" => Some(Self::Optional),
            "admins" => Some(Self::Admins),
            "all" => Some(Self::All),
            _ => None,
        }
    }
}

impl Policy {
    pub async fn two_factor(&self) -> Result<TwoFactorPolicy> {
        let stored = self.stored(POLICY_KEY).await?;
        Ok(stored.map_or(TwoFactorPolicy::Optional, |text| {
            TwoFactorPolicy::parse(&text).unwrap_or(TwoFactorPolicy::All)
        }))
    }

    pub async fn set_two_factor(&self, policy: TwoFactorPolicy) -> Result<()> {
        self.store(POLICY_KEY, policy.as_str()).await?;
        sqlx::query("UPDATE users SET remember_token = NULL WHERE remember_token IS NOT NULL")
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn set_two_factor_by(&self, policy: TwoFactorPolicy, actor_id: i64) -> Result<()> {
        let covers_actor = matches!(policy, TwoFactorPolicy::All | TwoFactorPolicy::Admins);
        if covers_actor && !second_factor_applies_by_enrollment(&self.db, actor_id).await? {
            return Err(crate::Error::invalid(
                "twoFactorPolicy",
                "set up a second factor for your own account first, or you would lock yourself out",
            ));
        }
        self.set_two_factor(policy).await
    }

    pub async fn must_enroll(&self, user_id: i64) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT COALESCE(NOT (EXISTS (SELECT FROM user_security WHERE user_id = $1 AND totp_confirmed_at IS NOT NULL)
                                OR EXISTS (SELECT FROM passkeys WHERE user_id = $1))
                    AND (COALESCE((SELECT value FROM settings WHERE key = $2) NOT IN ('off', 'optional', 'admins'), FALSE)
                         OR ((SELECT value FROM settings WHERE key = $2) = 'admins'
                             AND (SELECT is_admin FROM users WHERE id = $1))), FALSE)",
        )
        .bind(user_id)
        .bind(POLICY_KEY)
        .fetch_one(&self.db)
        .await?)
    }
}

pub(crate) async fn second_factor_applies(db: &PgPool, user_id: i64) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM user_security WHERE user_id = $1 AND totp_confirmed_at IS NOT NULL)
             OR EXISTS (SELECT FROM passkeys WHERE user_id = $1)
             OR COALESCE((SELECT value FROM settings WHERE key = $2) NOT IN ('off', 'optional', 'admins'), FALSE)
             OR COALESCE((SELECT value FROM settings WHERE key = $2) = 'admins'
                 AND (SELECT is_admin FROM users WHERE id = $1), FALSE)",
    )
    .bind(user_id)
    .bind(POLICY_KEY)
    .fetch_one(db)
    .await?)
}

pub(crate) async fn second_factor_applies_by_enrollment(db: &PgPool, user_id: i64) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM user_security WHERE user_id = $1 AND totp_confirmed_at IS NOT NULL)
             OR EXISTS (SELECT FROM passkeys WHERE user_id = $1)",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?)
}
