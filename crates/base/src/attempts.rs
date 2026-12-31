use std::cmp::Ordering;

use sqlx::PgConnection;

use crate::secret::unix_now;
use crate::{Db, Error, Result};

const LONGEST_WINDOW: i64 = 86_400;
const CLEANUP_ONE_IN: u32 = 256;

const COUNT: &str = "INSERT INTO login_attempts AS kept (key, attempts, started) VALUES ($1, 1, $2)
    ON CONFLICT (key) DO UPDATE SET
        attempts = CASE WHEN kept.started <= $2 - $3 THEN 1 ELSE kept.attempts + 1 END,
        started = CASE WHEN kept.started <= $2 - $3 THEN $2 ELSE kept.started END
    RETURNING attempts";
const FORGET: &str = "DELETE FROM login_attempts WHERE key = $1";
const TAKE_BACK: &str =
    "UPDATE login_attempts SET attempts = GREATEST(attempts - 1, 0) WHERE key = $1";
const HOLD: &str = "INSERT INTO login_attempts AS kept (key, attempts, started) VALUES ($1, 0, $2)
    ON CONFLICT (key) DO UPDATE SET
        attempts = CASE WHEN kept.started <= $2 - $3 THEN 0 ELSE kept.attempts END,
        started = CASE WHEN kept.attempts = 0 OR kept.started <= $2 - $3 THEN $2
            ELSE kept.started END
    RETURNING attempts";
const ONE_MORE: &str = "UPDATE login_attempts SET attempts = attempts + 1 WHERE key = $1";
const CLEAN_UP: &str = "DELETE FROM login_attempts WHERE started <= $1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Open,
    JustOver,
    Over,
}

#[derive(Clone, Copy, Debug)]
pub struct Attempts {
    limit: i32,
    window: i64,
}

impl Attempts {
    pub const fn new(limit: i32, window: i64) -> Self {
        assert!(window <= LONGEST_WINDOW);
        Self { limit, window }
    }

    pub async fn count(self, db: &Db, key: &str) -> Result<()> {
        self.tally(db, key).await.map(|_| ())
    }

    pub async fn tally(self, db: &Db, key: &str) -> Result<i32> {
        let attempts: i32 = sqlx::query_scalar(COUNT)
            .bind(key)
            .bind(unix_now())
            .bind(self.window)
            .fetch_one(&mut *db.connection().await?)
            .await?;
        if rand::random_ratio(1, CLEANUP_ONE_IN) {
            Self::clean_up(db).await?;
        }
        if attempts > self.limit {
            return Err(Error::Throttled);
        }
        Ok(attempts)
    }

    pub async fn hold(self, c: &mut PgConnection, key: &str) -> Result<Held> {
        let attempts: i32 = sqlx::query_scalar(HOLD)
            .bind(key)
            .bind(unix_now())
            .bind(self.window)
            .fetch_one(c)
            .await?;
        Ok(match attempts.cmp(&self.limit) {
            Ordering::Less => Held::Open,
            Ordering::Equal => Held::JustOver,
            Ordering::Greater => Held::Over,
        })
    }

    pub async fn one_more(c: &mut PgConnection, key: &str) -> Result<()> {
        sqlx::query(ONE_MORE).bind(key).execute(c).await?;
        Ok(())
    }

    pub async fn clean_up(db: &Db) -> Result<()> {
        sqlx::query(CLEAN_UP)
            .bind(unix_now() - LONGEST_WINDOW)
            .execute(&mut *db.connection().await?)
            .await?;
        Ok(())
    }

    pub async fn take_back(db: &Db, key: &str) -> Result<()> {
        change(db, TAKE_BACK, key).await
    }

    pub async fn forget(db: &Db, key: &str) -> Result<()> {
        change(db, FORGET, key).await
    }
}

async fn change(db: &Db, statement: &'static str, key: &str) -> Result<()> {
    sqlx::query(statement)
        .bind(key)
        .execute(&mut *db.connection().await?)
        .await?;
    Ok(())
}

pub fn address_key(address: &str) -> String {
    match address.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => {
            let [a, b, c, d, ..] = v6.segments();
            format!("{a:x}:{b:x}:{c:x}:{d:x}::/64")
        }
        Ok(std::net::IpAddr::V4(v4)) => v4.to_string(),
        Err(_) => address.to_owned(),
    }
}

pub fn wider_network_key(address: &str) -> String {
    match address.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => {
            let [a, b, c, ..] = v6.segments();
            format!("{a:x}:{b:x}:{c:x}::/48")
        }
        Ok(std::net::IpAddr::V4(v4)) => {
            let [a, b, c, _] = v4.octets();
            format!("{a}.{b}.{c}.0/24")
        }
        Err(_) => address.to_owned(),
    }
}
