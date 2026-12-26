use std::sync::Arc;
use std::time::Duration;

use sqlx::{PgConnection, PgPool};

use crate::attempts::{Attempts, address_key};
use crate::identity::{Policy, second_factor_applies};
use crate::users::{User, Users};
use acloud_base::rights::commit_rights;
use acloud_base::secret::{digest, random_token, unix_now};
use acloud_base::{Error, Result};

mod app_only;
mod flights;
mod kept;

use flights::Flights;
use kept::{By, Key, SignIn, SignIns};

const ISSUE: &str = include_str!("../sql/issue_for_app.sql");
const TOKEN_LENGTH: usize = 72;
const FLOW_TOKEN_LENGTH: usize = 128;
const MAX_NAME_LENGTH: usize = 120;
const FLOW_LIFETIME: i64 = 20 * 60;
const MAX_FAILURES: u32 = 10;
const MAX_OPEN_FLOWS: i64 = 1000;
const MAX_FLOWS_PER_ADDRESS: u32 = 20;
const MAX_FAILURES_PER_ADDRESS: u32 = 40;
const FLOW_WINDOW: Duration = Duration::from_secs(20 * 60);
const FAILURE_WINDOW: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct AppToken {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub last_ip: Option<String>,
    pub plugin_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct LoginFlow {
    pub poll_token: String,
    pub login_token: String,
}

#[derive(Clone)]
pub struct Tokens {
    db: PgPool,
    users: Users,
    kept: Arc<SignIns>,
    attempts: Attempts,
    spray: Attempts,
    flows: Attempts,
    inflight: Flights,
}

impl Tokens {
    pub fn new(db: PgPool, users: Users) -> Self {
        Self {
            attempts: Attempts::new(db.clone(), MAX_FAILURES, FAILURE_WINDOW),
            spray: Attempts::new(db.clone(), MAX_FAILURES_PER_ADDRESS, FAILURE_WINDOW),
            flows: Attempts::new(db.clone(), MAX_FLOWS_PER_ADDRESS, FLOW_WINDOW),
            db,
            users,
            kept: Arc::default(),
            inflight: Flights::default(),
        }
    }

    pub async fn authenticate(&self, login: &str, secret: &str, client: &str) -> Result<Arc<User>> {
        let key = self.kept.key(login, secret);
        if let Some(user) = self.signed_in_before(&key, login).await? {
            return Ok(Arc::new(user));
        }
        let flight = self.inflight.board(key);
        let _turn = flight.turn.lock().await;
        let outcome = match self.signed_in_before(&key, login).await {
            Ok(None) => self.verify(login, secret, client, key).await,
            Ok(Some(user)) => Ok(user),
            Err(error) => Err(error),
        };
        outcome.map(Arc::new)
    }

    async fn verify(&self, login: &str, secret: &str, client: &str, key: Key) -> Result<User> {
        let place = format!("addr|{}", address_key(client));
        let sprayed = self.spray.reserve(&place).await?;
        let reservation = self.attempts.reserve_login(client, login).await?;
        let found = match self
            .claim(app_only::Opens::Account, login, secret, client)
            .await?
        {
            Some(claimed) => Ok((claimed.user, By::AppPassword(claimed.token_id))),
            None => self.password_user(login, secret).await,
        };
        let (user, by) = found?;
        self.attempts.refund(&reservation).await?;
        self.spray.release(&sprayed).await?;
        let person = user.id;
        self.kept.keep(key, SignIn { person, by });
        Ok(user)
    }

    pub async fn count_agent_failure(&self, client: &str) -> Result<()> {
        let place = format!("agent|{}", address_key(client));
        self.spray.reserve(&place).await.map(|_| ())
    }

    pub async fn issue(&self, user_id: i64, name: &str) -> Result<(AppToken, String)> {
        self.issue_for(user_id, name, None).await
    }

    pub async fn issue_for(
        &self,
        user_id: i64,
        name: &str,
        app: Option<&str>,
    ) -> Result<(AppToken, String)> {
        let secret = random_token(TOKEN_LENGTH);
        let token = sqlx::query_as(ISSUE)
            .bind(user_id)
            .bind(name.chars().take(MAX_NAME_LENGTH).collect::<String>())
            .bind(digest(&secret).as_slice())
            .bind(unix_now())
            .bind(app)
            .fetch_one(&self.db)
            .await?;
        Ok((token, secret))
    }

    pub async fn list(&self, user_id: i64) -> Result<Vec<AppToken>> {
        Ok(sqlx::query_as(
            "SELECT id, name, created_at, last_used_at, last_ip, plugin_id FROM app_tokens
             WHERE user_id = $1 ORDER BY id DESC",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn revoke(&self, user_id: i64, id: i64) -> Result<()> {
        let mut tx = self.db.begin().await?;
        let removed = sqlx::query("DELETE FROM app_tokens WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        commit_rights(tx).await?;
        if removed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub async fn revoke_secret(&self, user_id: i64, secret: &str) -> Result<()> {
        let mut tx = self.db.begin().await?;
        let removed = sqlx::query("DELETE FROM app_tokens WHERE user_id = $1 AND token_hash = $2")
            .bind(user_id)
            .bind(digest(secret).as_slice())
            .execute(&mut *tx)
            .await?;
        commit_rights(tx).await?;
        if removed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub async fn start_flow(&self, client_name: &str, address: &str) -> Result<LoginFlow> {
        self.flows
            .reserve(&format!("flow|{}", address_key(address)))
            .await?;
        let flow = LoginFlow {
            poll_token: random_token(FLOW_TOKEN_LENGTH),
            login_token: random_token(FLOW_TOKEN_LENGTH),
        };
        let now = unix_now();
        sqlx::query("DELETE FROM login_flows WHERE expires_at < $1")
            .bind(now)
            .execute(&self.db)
            .await?;
        let open: i64 =
            sqlx::query_scalar("SELECT count(*) FROM login_flows WHERE expires_at >= $1")
                .bind(now)
                .fetch_one(&self.db)
                .await?;
        if open >= MAX_OPEN_FLOWS {
            return Err(Error::Throttled);
        }
        sqlx::query(
            "INSERT INTO login_flows (poll_hash, login_hash, client_name, expires_at)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(digest(&flow.poll_token).as_slice())
        .bind(digest(&flow.login_token).as_slice())
        .bind(
            client_name
                .chars()
                .take(MAX_NAME_LENGTH)
                .collect::<String>(),
        )
        .bind(now + FLOW_LIFETIME)
        .execute(&self.db)
        .await?;
        Ok(flow)
    }

    pub async fn flow_client(&self, login_token: &str) -> Result<String> {
        Ok(sqlx::query_scalar(
            "SELECT client_name FROM login_flows
             WHERE login_hash = $1 AND user_id IS NULL AND expires_at >= $2",
        )
        .bind(digest(login_token).as_slice())
        .bind(unix_now())
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn grant_flow(&self, login_token: &str, user_id: i64) -> Result<()> {
        let granted = sqlx::query(
            "UPDATE login_flows SET user_id = $2
             WHERE login_hash = $1 AND user_id IS NULL AND expires_at >= $3",
        )
        .bind(digest(login_token).as_slice())
        .bind(user_id)
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        if granted.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub async fn poll_flow(&self, poll_token: &str) -> Result<(User, String)> {
        let (user_id, client_name): (i64, String) = sqlx::query_as(
            "DELETE FROM login_flows
             WHERE poll_hash = $1 AND user_id IS NOT NULL AND expires_at >= $2
             RETURNING user_id, client_name",
        )
        .bind(digest(poll_token).as_slice())
        .bind(unix_now())
        .fetch_one(&self.db)
        .await?;
        let user = self.users.find(user_id).await?;
        if user.is_disabled {
            return Err(Error::Unauthorized);
        }
        let (_, secret) = self.issue(user_id, &client_name).await?;
        Ok((user, secret))
    }

    async fn password_user(&self, login: &str, secret: &str) -> Result<(User, By)> {
        let (user, hash) = self.users.verify_login(login, secret).await?;
        let closed = Policy::new(self.db.clone());
        if closed.refuses_password(user.is_admin).await?
            || second_factor_applies(&self.db, user.id).await?
        {
            return Err(Error::Unauthorized);
        }
        Ok((user, By::Password(hash)))
    }
}

pub async fn revoke_tokens_of(db: &PgPool, user_id: i64) -> Result<u64> {
    let mut tx = db.begin().await?;
    let ended = end_access_of(&mut tx, user_id).await?;
    commit_rights(tx).await?;
    Ok(ended.app_passwords + ended.agent_tokens)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EndedAccess {
    pub app_passwords: u64,
    pub agent_tokens: u64,
}

pub async fn end_access_of(tx: &mut PgConnection, user_id: i64) -> Result<EndedAccess> {
    let apps = sqlx::query("DELETE FROM app_tokens WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let agents = sqlx::query("UPDATE agent_tokens SET revoked_at = extract(epoch FROM now())::bigint WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    Ok(EndedAccess {
        app_passwords: apps.rows_affected(),
        agent_tokens: agents.rows_affected(),
    })
}
