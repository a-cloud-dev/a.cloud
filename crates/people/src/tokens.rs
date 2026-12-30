use std::sync::Arc;

use crate::By as Actor;
use acloud_base::{Attempts, Db, address_key};
use sqlx::{PgConnection, PgPool};

use crate::guesses::{self, Guesses, Place};
use crate::identity::second_factor_applies;
use crate::person_named;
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
const MAX_OPEN_FLOWS: i64 = 1000;
const LOGINS: Attempts = Attempts::new(10, 60);
const LOGINS_PER_ADDRESS: Attempts = Attempts::new(40, 60);
const FLOWS_PER_ADDRESS: Attempts = Attempts::new(20, FLOW_LIFETIME);
const ATTEMPT_KEY: &str = concat!(
    "SELECT $1 || '|' || COALESCE(",
    person_named!("$2"),
    "::text, 'x:' || lower($2))"
);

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

struct LoginAttempt {
    address: String,
    person: String,
}

#[derive(Clone)]
pub struct Tokens {
    db: PgPool,
    users: Users,
    guesses: Guesses,
    kept: Arc<SignIns>,
    base: Db,
    inflight: Flights,
}

impl Tokens {
    pub fn new(db: PgPool, users: Users) -> Self {
        Self {
            base: Db::new(db.clone()),
            guesses: Guesses::new(db.clone()),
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
        let attempt = self.count_login(login, client).await?;
        let found = match self
            .claim(app_only::Opens::Account, login, secret, client)
            .await?
        {
            Some(claimed) => Ok((claimed.user, By::AppPassword(claimed.token_id))),
            None => self.password_user(login, secret, client).await,
        };
        let (user, by) = found?;
        self.forgive(&attempt).await?;
        let person = user.id;
        self.kept.keep(key, SignIn { person, by });
        Ok(user)
    }

    async fn count_login(&self, login: &str, client: &str) -> Result<LoginAttempt> {
        let address = format!("addr|{}", address_key(client));
        LOGINS_PER_ADDRESS.count(&self.base, &address).await?;
        let person: String = sqlx::query_scalar(ATTEMPT_KEY)
            .bind(client)
            .bind(login)
            .fetch_one(&self.db)
            .await?;
        LOGINS.count(&self.base, &person).await?;
        Ok(LoginAttempt { address, person })
    }

    async fn forgive(&self, attempt: &LoginAttempt) -> Result<()> {
        Attempts::forget(&self.base, &attempt.person).await?;
        Attempts::take_back(&self.base, &attempt.address).await
    }

    pub async fn count_agent_failure(&self, client: &str) -> Result<()> {
        let place = format!("agent|{}", address_key(client));
        LOGINS_PER_ADDRESS.count(&self.base, &place).await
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
        let place = format!("flow|{}", address_key(address));
        FLOWS_PER_ADDRESS.count(&self.base, &place).await?;
        let flow = LoginFlow {
            poll_token: random_token(FLOW_TOKEN_LENGTH),
            login_token: random_token(FLOW_TOKEN_LENGTH),
        };
        let now = unix_now();
        sqlx::query("DELETE FROM login_flows WHERE expires_at < $1")
            .bind(now)
            .execute(&self.db)
            .await?;
        sqlx::query(
            "DELETE FROM login_flows WHERE poll_hash IN (
                 SELECT poll_hash FROM login_flows
                 ORDER BY (user_id IS NULL), expires_at DESC, poll_hash
                 OFFSET $1)",
        )
        .bind(MAX_OPEN_FLOWS - 1)
        .execute(&self.db)
        .await?;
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

    async fn password_user(&self, login: &str, secret: &str, client: &str) -> Result<(User, By)> {
        let places: Vec<Place> = Place::network(client).into_iter().collect();
        let guess = match self.guesses.admit(login, &places).await {
            Ok(guess) => guess,
            Err(refused) => {
                if matches!(refused, Error::Throttled) {
                    self.guesses
                        .note(login, client, "basic", "password_paused")
                        .await?;
                }
                return Err(refused);
            }
        };
        let (user, hash) = match self.users.verify_login(login, secret).await {
            Ok(found) => found,
            Err(error) => {
                if matches!(error, Error::Unauthorized) {
                    if secret.len() == TOKEN_LENGTH {
                        self.guesses.count_once(&guess, secret).await?;
                    }
                    self.guesses
                        .note(login, client, "basic", "password_incorrect")
                        .await?;
                }
                return Err(error);
            }
        };
        self.guesses.forgive(&guess).await?;
        if second_factor_applies(&self.db, user.id).await? {
            return Err(Error::Unauthorized);
        }
        guesses::remember(&mut *self.db.acquire().await?, user.id, &places).await?;
        Ok((user, By::Password(hash)))
    }
}

pub async fn revoke_tokens_of(db: &PgPool, by: &Actor<'_>, user_id: i64) -> Result<u64> {
    let (mut tx, _) = by.begin_administering(db).await?;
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
