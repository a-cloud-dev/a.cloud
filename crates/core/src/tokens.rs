use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use acloud_base::{Attempts, Db, address_key};
use sqlx::PgPool;

use crate::identity::second_factor_applies;
use crate::secret::{digest, random_token, unix_now};
use crate::users::{User, Users, person_named};
use crate::{Error, Result};

mod app_only;

const TOKEN_LENGTH: usize = 72;
const FLOW_TOKEN_LENGTH: usize = 128;
const MAX_NAME_LENGTH: usize = 120;
const FLOW_LIFETIME: i64 = 20 * 60;
const CACHE_LIFETIME: Duration = Duration::from_secs(30);
const MAX_CACHED: usize = 10_000;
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

type Flights = HashMap<[u8; 32], Arc<tokio::sync::Mutex<()>>>;
type Verified = HashMap<[u8; 32], (Arc<User>, Instant, u64, bool)>;

#[derive(Clone)]
pub struct Tokens {
    db: PgPool,
    users: Users,
    verified: Arc<Mutex<Verified>>,
    base: Db,
    inflight: Arc<Mutex<Flights>>,
    revoked: Arc<AtomicU64>,
}

impl Tokens {
    pub(crate) fn new(db: PgPool, users: Users) -> Self {
        Self {
            base: Db::new(db.clone()),
            db,
            users,
            verified: Arc::default(),
            inflight: Arc::default(),
            revoked: Arc::default(),
        }
    }

    pub fn revocations(&self) -> u64 {
        self.revoked
            .load(Ordering::Acquire)
            .wrapping_add(self.users.generation())
    }

    pub async fn authenticate(&self, login: &str, secret: &str, client: &str) -> Result<Arc<User>> {
        let key = digest(&format!("{}\0{secret}", login.to_lowercase()));
        if let Some(hit) = self.cached(&key) {
            return self.recheck(&key, hit).await;
        }
        let flight = self.flight(key);
        let _turn = flight.lock().await;
        let outcome = match self.cached(&key) {
            Some(hit) => self.recheck(&key, hit).await,
            None => self.verify(login, secret, client, key).await,
        };
        drop(_turn);
        self.land(&key, flight);
        outcome
    }

    async fn verify(
        &self,
        login: &str,
        secret: &str,
        client: &str,
        key: [u8; 32],
    ) -> Result<Arc<User>> {
        let generation = self.users.generation();
        let attempt = self.count_login(login, client).await?;
        let (found, via_password) = match self.user_for_token(login, secret, client).await? {
            Some(user) => (Ok(user), false),
            None => (self.password_user(login, secret).await, true),
        };
        let user = Arc::new(found?);
        self.forgive(&attempt).await?;
        self.remember(key, Arc::clone(&user), generation, via_password);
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

    async fn recheck(&self, key: &[u8; 32], hit: (Arc<User>, bool)) -> Result<Arc<User>> {
        let (user, via_password) = hit;
        if via_password && second_factor_applies(&self.db, user.id).await? {
            self.verified
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(key);
            return Err(Error::Unauthorized);
        }
        Ok(user)
    }

    fn flight(&self, key: [u8; 32]) -> Arc<tokio::sync::Mutex<()>> {
        let mut inflight = self.inflight.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(inflight.entry(key).or_default())
    }

    fn land(&self, key: &[u8; 32], flight: Arc<tokio::sync::Mutex<()>>) {
        let mut inflight = self.inflight.lock().unwrap_or_else(PoisonError::into_inner);
        if Arc::strong_count(&flight) <= 2 {
            inflight.remove(key);
        }
    }

    pub async fn issue(&self, user_id: i64, name: &str) -> Result<(AppToken, String)> {
        let secret = random_token(TOKEN_LENGTH);
        let token = sqlx::query_as(
            "INSERT INTO app_tokens (user_id, name, token_hash, created_at)
             VALUES ($1, $2, $3, $4) RETURNING id, name, created_at, last_used_at, last_ip",
        )
        .bind(user_id)
        .bind(name.chars().take(MAX_NAME_LENGTH).collect::<String>())
        .bind(digest(&secret).as_slice())
        .bind(unix_now())
        .fetch_one(&self.db)
        .await?;
        Ok((token, secret))
    }

    pub async fn list(&self, user_id: i64) -> Result<Vec<AppToken>> {
        Ok(sqlx::query_as(
            "SELECT id, name, created_at, last_used_at, last_ip FROM app_tokens
             WHERE user_id = $1 ORDER BY id DESC",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn revoke(&self, user_id: i64, id: i64) -> Result<()> {
        let removed = sqlx::query("DELETE FROM app_tokens WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.db)
            .await?;
        self.forget_all();
        if removed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub async fn revoke_secret(&self, user_id: i64, secret: &str) -> Result<()> {
        let removed = sqlx::query("DELETE FROM app_tokens WHERE user_id = $1 AND token_hash = $2")
            .bind(user_id)
            .bind(digest(secret).as_slice())
            .execute(&self.db)
            .await?;
        self.forget_all();
        if removed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub fn forget_all(&self) {
        self.revoked.fetch_add(1, Ordering::AcqRel);
        self.verified
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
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

    async fn password_user(&self, login: &str, secret: &str) -> Result<User> {
        let user = self.users.verify_password(login, secret).await?;
        if second_factor_applies(&self.db, user.id).await? {
            return Err(Error::Unauthorized);
        }
        Ok(user)
    }

    async fn user_for_token(
        &self,
        login: &str,
        secret: &str,
        client: &str,
    ) -> Result<Option<User>> {
        if secret.len() != TOKEN_LENGTH {
            return Ok(None);
        }
        Ok(sqlx::query_as(concat!(
            "UPDATE app_tokens SET last_used_at = $3, last_ip = $4 FROM users
             WHERE token_hash = $1 AND users.id = user_id AND NOT is_disabled
               AND users.id = ",
            person_named!("$2"),
            " RETURNING users.*",
        ))
        .bind(digest(secret).as_slice())
        .bind(login)
        .bind(unix_now())
        .bind(client.chars().take(64).collect::<String>())
        .fetch_optional(&self.db)
        .await?)
    }

    fn cached(&self, key: &[u8; 32]) -> Option<(Arc<User>, bool)> {
        self.verified
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .filter(|(_, since, generation, _)| {
                since.elapsed() < CACHE_LIFETIME && *generation == self.users.generation()
            })
            .map(|(user, _, _, via_password)| (Arc::clone(user), *via_password))
    }

    fn remember(&self, key: [u8; 32], user: Arc<User>, generation: u64, via_password: bool) {
        let mut verified = self.verified.lock().unwrap_or_else(PoisonError::into_inner);
        if verified.len() >= MAX_CACHED {
            verified.retain(|_, (_, since, _, _)| since.elapsed() < CACHE_LIFETIME);
        }
        if verified.len() < MAX_CACHED {
            verified.insert(key, (user, Instant::now(), generation, via_password));
        }
    }
}
