use sqlx::PgPool;

use super::{sso_groups, sso_sync, sso_users};
use crate::identity::Provider;
use crate::position::{Changeable, deliver, let_go};
use crate::users::{User, Users};
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Told {
    #[default]
    Nothing,
    Unclear,
    Text(String),
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SsoClaims {
    pub issuer: String,
    pub subject: String,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub email: Option<String>,
    pub email_verified: bool,
    pub quota_bytes: Option<i64>,
    pub groups: Option<Vec<String>>,
    pub is_admin: Option<bool>,
    #[serde(default)]
    pub title: Told,
    #[serde(default)]
    pub department: Told,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denial {
    Disabled,
    DomainNotAllowed,
    GroupNotAllowed,
    NoAccount,
    EmailUnverified,
}

#[derive(Debug)]
pub enum Resolution {
    SignedIn {
        user: Box<User>,
        created: bool,
        linked: bool,
    },
    LinkRequired {
        user_id: i64,
    },
    Denied(Denial),
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct LinkedIdentity {
    pub id: i64,
    pub provider_label: Option<String>,
    pub issuer: String,
    pub email: Option<String>,
    pub created_at: i64,
    pub last_login_at: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct Known {
    id: i64,
    user_id: i64,
}

#[derive(Clone)]
pub struct Links {
    db: PgPool,
    users: Users,
}

impl Links {
    pub const fn new(db: PgPool, users: Users) -> Self {
        Self { db, users }
    }

    pub async fn resolve(
        &self,
        provider: &Provider,
        claims: &SsoClaims,
        confirmed_user: Option<i64>,
    ) -> Result<Resolution> {
        if let Some(denial) = restriction(provider, claims) {
            return Ok(Resolution::Denied(denial));
        }
        if let Some(known) = self.known(&claims.issuer, &claims.subject).await? {
            return self
                .sign_in_known(provider, claims, known, confirmed_user)
                .await;
        }
        if let Some(user_id) = confirmed_user {
            return self.link_and_sign_in(provider, claims, user_id).await;
        }
        if let Some(existing) = self.by_email(claims).await? {
            return self.meet_existing(provider, claims, existing).await;
        }
        if provider.auto_create {
            return self.create_and_sign_in(provider, claims).await;
        }
        Ok(Resolution::Denied(Denial::NoAccount))
    }

    pub async fn link(&self, user_id: i64, provider: &Provider, claims: &SsoClaims) -> Result<()> {
        sqlx::query(
            "INSERT INTO identities (user_id, provider_id, issuer, subject, email, created_at, last_login_at)
             VALUES ($1, $2, $3, $4, $5, $6, $6)",
        )
        .bind(user_id)
        .bind(provider.id)
        .bind(&claims.issuer)
        .bind(&claims.subject)
        .bind(claims.email.as_deref().filter(|_| claims.email_verified))
        .bind(unix_now())
        .execute(&self.db)
        .await
        .map_err(|error| Error::from(error).or_exists("identity"))?;
        Ok(())
    }

    pub async fn has_password(&self, user_id: i64) -> Result<bool> {
        Ok(
            sqlx::query_scalar("SELECT password <> $2 FROM users WHERE id = $1")
                .bind(user_id)
                .bind(crate::users::NO_PASSWORD)
                .fetch_one(&self.db)
                .await?,
        )
    }

    pub async fn list(&self, user_id: i64) -> Result<Vec<LinkedIdentity>> {
        Ok(sqlx::query_as(
            "SELECT i.id, p.label AS provider_label, i.issuer, i.email, i.created_at, i.last_login_at
             FROM identities i LEFT JOIN oidc_providers p ON p.id = i.provider_id
             WHERE i.user_id = $1 ORDER BY i.id",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn unlink(&self, user_id: i64, identity_id: i64) -> Result<()> {
        let mut tx = self.db.begin().await?;
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM identities WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;
        let has_password: bool =
            sqlx::query_scalar("SELECT password <> $2 FROM users WHERE id = $1")
                .bind(user_id)
                .bind(crate::users::NO_PASSWORD)
                .fetch_one(&mut *tx)
                .await?;
        if left <= 1 && !has_password {
            return Err(Error::invalid(
                "identity",
                "this is the only way to sign in to this account",
            ));
        }
        let provider: Option<i64> = sqlx::query_scalar(
            "DELETE FROM identities WHERE id = $1 AND user_id = $2 RETURNING provider_id",
        )
        .bind(identity_id)
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
        if let Some(provider) = provider {
            let_go(&mut tx, provider, Changeable::ALL, Some(user_id)).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn known(&self, issuer: &str, subject: &str) -> Result<Option<Known>> {
        Ok(
            sqlx::query_as("SELECT id, user_id FROM identities WHERE issuer = $1 AND subject = $2")
                .bind(issuer)
                .bind(subject)
                .fetch_optional(&self.db)
                .await?,
        )
    }

    async fn by_email(&self, claims: &SsoClaims) -> Result<Option<User>> {
        let Some(email) = claims.email.as_deref() else {
            return Ok(None);
        };
        Ok(
            sqlx::query_as(
                "SELECT * FROM users WHERE email_confirmed AND lower(email) = lower($1)",
            )
            .bind(email)
            .fetch_optional(&self.db)
            .await?,
        )
    }

    async fn sign_in_known(
        &self,
        provider: &Provider,
        claims: &SsoClaims,
        known: Known,
        confirmed_user: Option<i64>,
    ) -> Result<Resolution> {
        if confirmed_user.is_some_and(|user_id| user_id != known.user_id) {
            return Err(Error::AlreadyExists("identity".to_owned()));
        }
        let user = self.users.find(known.user_id).await?;
        if user.is_disabled {
            return Ok(Resolution::Denied(Denial::Disabled));
        }
        sqlx::query("UPDATE identities SET last_login_at = $2, provider_id = $3 WHERE id = $1")
            .bind(known.id)
            .bind(unix_now())
            .bind(provider.id)
            .execute(&self.db)
            .await?;
        let user = self.synchronized(provider, claims, user).await?;
        Ok(Resolution::SignedIn {
            user: Box::new(user),
            created: false,
            linked: false,
        })
    }

    async fn link_and_sign_in(
        &self,
        provider: &Provider,
        claims: &SsoClaims,
        user_id: i64,
    ) -> Result<Resolution> {
        let user = self.users.find(user_id).await?;
        if user.is_disabled {
            return Ok(Resolution::Denied(Denial::Disabled));
        }
        self.link(user_id, provider, claims).await?;
        let user = self.synchronized(provider, claims, user).await?;
        Ok(Resolution::SignedIn {
            user: Box::new(user),
            created: false,
            linked: true,
        })
    }

    async fn meet_existing(
        &self,
        provider: &Provider,
        claims: &SsoClaims,
        existing: User,
    ) -> Result<Resolution> {
        if !claims.email_verified {
            return Ok(Resolution::Denied(Denial::EmailUnverified));
        }
        if existing.is_disabled {
            return Ok(Resolution::Denied(Denial::Disabled));
        }
        if provider.link_by_verified_email && !existing.is_admin {
            return self.link_and_sign_in(provider, claims, existing.id).await;
        }
        Ok(Resolution::LinkRequired {
            user_id: existing.id,
        })
    }

    async fn create_and_sign_in(
        &self,
        provider: &Provider,
        claims: &SsoClaims,
    ) -> Result<Resolution> {
        let user =
            sso_users::create(self.users.homes(), self.users.base(), provider, claims).await?;
        let user = self.synchronized(provider, claims, user).await?;
        Ok(Resolution::SignedIn {
            user: Box::new(user),
            created: true,
            linked: true,
        })
    }

    async fn synchronized(
        &self,
        provider: &Provider,
        claims: &SsoClaims,
        user: User,
    ) -> Result<User> {
        let user = deliver(&self.db, provider, claims, user).await?;
        let user = sso_sync::attributes(&self.db, &self.users, claims, user).await?;
        if let Some(groups) = &claims.groups {
            sso_groups::sync(&self.db, user.id, groups, provider.sync_groups).await?;
        }
        Ok(user)
    }
}

fn restriction(provider: &Provider, claims: &SsoClaims) -> Option<Denial> {
    if !provider.allowed_domains.is_empty() {
        let domain = claims
            .email
            .as_deref()
            .filter(|_| claims.email_verified)
            .and_then(|email| email.rsplit_once('@'))
            .map(|(_, domain)| domain.to_lowercase());
        if !domain.is_some_and(|domain| provider.allowed_domains.contains(&domain)) {
            return Some(Denial::DomainNotAllowed);
        }
    }
    if !provider.allowed_groups.is_empty() {
        let in_group = claims.groups.as_ref().is_some_and(|groups| {
            groups
                .iter()
                .any(|group| provider.allowed_groups.contains(group))
        });
        if !in_group {
            return Some(Denial::GroupNotAllowed);
        }
    }
    None
}
