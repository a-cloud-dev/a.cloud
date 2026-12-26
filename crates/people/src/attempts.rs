use std::time::Duration;

use sqlx::PgPool;

use crate::person_named;
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

const CLEANUP_ONE_IN: u8 = 128;
const KEPT_SECONDS: i64 = 24 * 60 * 60;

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

const RESERVE_KEY: &str = include_str!("../sql/reserve_attempt.sql");

#[derive(Clone)]
pub struct Attempts {
    db: PgPool,
    limit: i32,
    window: i64,
}

pub struct Reservation {
    pub key: String,
}

impl Attempts {
    pub fn new(db: PgPool, limit: u32, window: Duration) -> Self {
        Self {
            db,
            limit: i32::try_from(limit).unwrap_or(i32::MAX),
            window: i64::try_from(window.as_secs()).unwrap_or(i64::MAX),
        }
    }

    pub async fn reserve_login(&self, client: &str, login: &str) -> Result<Reservation> {
        let (key, attempts): (String, i32) = sqlx::query_as(RESERVE_LOGIN)
            .bind(client)
            .bind(login)
            .bind(unix_now())
            .bind(self.window)
            .fetch_one(&self.db)
            .await?;
        self.settle(key, attempts).await
    }

    pub async fn reserve(&self, key: &str) -> Result<Reservation> {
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
            self.forget_old().await?;
        }
        if attempts > self.limit {
            return Err(Error::Throttled);
        }
        Ok(Reservation { key })
    }

    async fn forget_old(&self) -> Result<()> {
        sqlx::query("DELETE FROM login_attempts WHERE started <= $1")
            .bind(unix_now() - KEPT_SECONDS)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn release(&self, reservation: &Reservation) -> Result<()> {
        sqlx::query(
            "UPDATE login_attempts SET attempts = GREATEST(attempts - 1, 0) WHERE key = $1",
        )
        .bind(&reservation.key)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn refund(&self, reservation: &Reservation) -> Result<()> {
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

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_secs(60);
    const LONG: Duration = Duration::from_secs(15 * 60);

    async fn age(db: &PgPool, seconds: i64) -> Result<()> {
        sqlx::query("UPDATE login_attempts SET started = started - $1")
            .bind(seconds)
            .execute(db)
            .await?;
        Ok(())
    }

    async fn kept(db: &PgPool) -> Result<i64> {
        Ok(sqlx::query_scalar("SELECT count(*) FROM login_attempts")
            .fetch_one(db)
            .await?)
    }

    #[sqlx::test(migrations = "../core/migrations")]
    async fn cleaning_for_a_short_window_keeps_what_a_longer_one_still_counts(db: PgPool) {
        let codes = Attempts::new(db.clone(), 1, LONG);
        let links = Attempts::new(db.clone(), 1, SHORT);
        codes.reserve("2fa|1").await.unwrap();
        age(&db, 10 * 60).await.unwrap();

        links.forget_old().await.unwrap();

        assert!(matches!(
            codes.reserve("2fa|1").await,
            Err(Error::Throttled)
        ));
    }

    #[sqlx::test(migrations = "../core/migrations")]
    async fn attempts_of_the_day_before_are_forgotten(db: PgPool) {
        let links = Attempts::new(db.clone(), 1, SHORT);
        links.reserve("link|1").await.unwrap();
        age(&db, 24 * 60 * 60).await.unwrap();

        links.forget_old().await.unwrap();

        assert_eq!(kept(&db).await.unwrap(), 0);
    }
}
