use std::time::Duration;

use sqlx::PgPool;

use crate::secret::unix_now;
use crate::users::person_named;
use crate::{Error, Result};

const CLEANUP_ONE_IN: u8 = 128;

const RESERVE_LOGIN: &str = concat!(
    "INSERT INTO login_attempts (key, attempts, started)
VALUES (
    $1 || '|' || COALESCE( ",
    person_named!("$2"),
    "::text,
        'x:' || lower($2)
    ),
    1,
    $3
)
ON CONFLICT (key) DO UPDATE SET
    attempts = CASE
        WHEN login_attempts.started <= $3 - $4 THEN 1
        ELSE login_attempts.attempts + 1
    END,
    started = CASE
        WHEN login_attempts.started <= $3 - $4 THEN $3
        ELSE login_attempts.started
    END
RETURNING key, attempts"
);

const RESERVE_KEY: &str = include_str!("../sql/accounts/reserve_attempt.sql");

#[derive(Clone)]
pub(crate) struct Attempts {
    db: PgPool,
    limit: i32,
    window: i64,
}

pub(crate) struct Reservation {
    pub key: String,
}

impl Attempts {
    pub(crate) fn new(db: PgPool, limit: u32, window: Duration) -> Self {
        Self {
            db,
            limit: i32::try_from(limit).unwrap_or(i32::MAX),
            window: i64::try_from(window.as_secs()).unwrap_or(i64::MAX),
        }
    }

    pub(crate) async fn reserve_login(&self, client: &str, login: &str) -> Result<Reservation> {
        let (key, attempts): (String, i32) = sqlx::query_as(RESERVE_LOGIN)
            .bind(client)
            .bind(login)
            .bind(unix_now())
            .bind(self.window)
            .fetch_one(&self.db)
            .await?;
        self.settle(key, attempts).await
    }

    pub(crate) async fn reserve(&self, key: &str) -> Result<Reservation> {
        let (key, attempts): (String, i32) = sqlx::query_as(RESERVE_KEY)
            .bind(key)
            .bind(unix_now())
            .bind(self.window)
            .fetch_one(&self.db)
            .await?;
        self.settle(key, attempts).await
    }

    async fn settle(&self, key: String, attempts: i32) -> Result<Reservation> {
        if rand::random::<u8>() < u8::MAX / CLEANUP_ONE_IN {
            sqlx::query("DELETE FROM login_attempts WHERE started <= $1")
                .bind(unix_now() - self.window)
                .execute(&self.db)
                .await?;
        }
        if attempts > self.limit {
            return Err(Error::Throttled);
        }
        Ok(Reservation { key })
    }

    pub(crate) async fn release(&self, reservation: &Reservation) -> Result<()> {
        sqlx::query(
            "UPDATE login_attempts SET attempts = GREATEST(attempts - 1, 0) WHERE key = $1",
        )
        .bind(&reservation.key)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub(crate) async fn refund(&self, reservation: &Reservation) -> Result<()> {
        sqlx::query("DELETE FROM login_attempts WHERE key = $1")
            .bind(&reservation.key)
            .execute(&self.db)
            .await?;
        Ok(())
    }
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
