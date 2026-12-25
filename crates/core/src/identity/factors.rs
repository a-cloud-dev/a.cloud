use std::time::Duration;

use sqlx::PgPool;

use super::recovery;
use crate::attempts::{Attempts, Reservation, address_key};
use crate::plugins::commit_rights;
use crate::secret::unix_now;
use crate::{Error, Result};

const MAX_FAILURES: u32 = 5;
const MAX_FAILURES_PER_USER: u32 = 30;
const MAX_PASSWORD_FAILURES: u32 = 10;
const FAILURE_WINDOW: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TotpState {
    pub sealed_secret: String,
    pub is_confirmed: bool,
}

#[derive(Clone)]
pub struct Factors {
    db: PgPool,
    attempts: Attempts,
    per_user: Attempts,
    passwords: Attempts,
}

pub struct Guess {
    pair: Option<Reservation>,
    user: Reservation,
    password: bool,
}

impl Factors {
    pub(crate) fn new(db: PgPool) -> Self {
        Self {
            attempts: Attempts::new(db.clone(), MAX_FAILURES, FAILURE_WINDOW),
            per_user: Attempts::new(db.clone(), MAX_FAILURES_PER_USER, FAILURE_WINDOW),
            passwords: Attempts::new(db.clone(), MAX_PASSWORD_FAILURES, FAILURE_WINDOW),
            db,
        }
    }

    pub async fn guess(&self, user_id: i64, address: &str) -> Result<Guess> {
        let place = address_key(address);
        let pair = self
            .attempts
            .reserve(&format!("2fa|{user_id}|{place}"))
            .await?;
        let user = self.per_user.reserve(&format!("2fa|{user_id}")).await?;
        Ok(Guess {
            pair: Some(pair),
            user,
            password: false,
        })
    }

    pub async fn guess_password(&self, user_id: i64) -> Result<Guess> {
        let user = self.passwords.reserve(&format!("pw|{user_id}")).await?;
        Ok(Guess {
            pair: None,
            user,
            password: true,
        })
    }

    pub async fn forgive(&self, guess: &Guess) -> Result<()> {
        if let Some(pair) = &guess.pair {
            self.attempts.refund(pair).await?;
        }
        if guess.password {
            return self.passwords.refund(&guess.user).await;
        }
        self.per_user.release(&guess.user).await
    }

    pub async fn totp(&self, user_id: i64) -> Result<Option<TotpState>> {
        let found: Option<(Option<String>, Option<i64>)> = sqlx::query_as(
            "SELECT totp_secret_sealed, totp_confirmed_at FROM user_security WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.db)
        .await?;
        Ok(found.and_then(|(sealed, confirmed)| {
            sealed.map(|sealed_secret| TotpState {
                sealed_secret,
                is_confirmed: confirmed.is_some(),
            })
        }))
    }

    pub async fn begin_totp(&self, user_id: i64, sealed_secret: &str) -> Result<()> {
        let changed = sqlx::query(
            "INSERT INTO user_security (user_id, totp_secret_sealed, totp_confirmed_at, totp_last_step)
             VALUES ($1, $2, NULL, 0)
             ON CONFLICT (user_id) DO UPDATE SET totp_secret_sealed = excluded.totp_secret_sealed,
               totp_last_step = 0
             WHERE user_security.totp_confirmed_at IS NULL",
        )
        .bind(user_id)
        .bind(sealed_secret)
        .execute(&self.db)
        .await?;
        if changed.rows_affected() == 0 {
            return Err(Error::AlreadyExists("authenticator".to_owned()));
        }
        Ok(())
    }

    pub async fn confirm_totp(&self, user_id: i64, step: i64) -> Result<Vec<String>> {
        let confirmed = sqlx::query(
            "UPDATE user_security SET totp_confirmed_at = $2, totp_last_step = $3
             WHERE user_id = $1 AND totp_secret_sealed IS NOT NULL AND totp_confirmed_at IS NULL",
        )
        .bind(user_id)
        .bind(unix_now())
        .bind(step)
        .execute(&self.db)
        .await?;
        if confirmed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        let codes = recovery::generate();
        recovery::replace(&self.db, user_id, &codes).await?;
        Ok(codes)
    }

    pub async fn claim_step(&self, user_id: i64, step: i64) -> Result<bool> {
        let claimed = sqlx::query(
            "UPDATE user_security SET totp_last_step = $2
             WHERE user_id = $1 AND totp_confirmed_at IS NOT NULL AND totp_last_step < $2",
        )
        .bind(user_id)
        .bind(step)
        .execute(&self.db)
        .await?;
        Ok(claimed.rows_affected() > 0)
    }

    pub async fn remove_totp(&self, user_id: i64) -> Result<()> {
        sqlx::query(
            "UPDATE user_security SET totp_secret_sealed = NULL, totp_confirmed_at = NULL, totp_last_step = 0
             WHERE user_id = $1",
        )
        .bind(user_id)
        .execute(&self.db)
        .await?;
        self.drop_recovery_without_factor(user_id).await
    }

    pub async fn enrolled(&self) -> Result<Vec<(i64, String)>> {
        Ok(sqlx::query_as(
            "SELECT id, username FROM users
             WHERE EXISTS (SELECT FROM user_security WHERE user_id = users.id AND totp_confirmed_at IS NOT NULL)
                OR EXISTS (SELECT FROM passkeys WHERE user_id = users.id)
             ORDER BY lower(username)",
        )
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn has_factor(&self, user_id: i64) -> Result<bool> {
        super::policy::second_factor_applies_by_enrollment(&self.db, user_id).await
    }

    pub async fn regenerate_recovery(&self, user_id: i64) -> Result<Vec<String>> {
        if !self.has_factor(user_id).await? {
            return Err(Error::invalid("recovery", "set up a second factor first"));
        }
        let codes = recovery::generate();
        recovery::replace(&self.db, user_id, &codes).await?;
        Ok(codes)
    }

    pub async fn use_recovery(&self, user_id: i64, code: &str) -> Result<()> {
        recovery::consume(&self.db, user_id, code).await
    }

    pub async fn recovery_remaining(&self, user_id: i64) -> Result<i64> {
        recovery::remaining(&self.db, user_id).await
    }

    pub async fn reset_all(&self, user_id: i64) -> Result<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query("DELETE FROM recovery_codes WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM passkeys WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE user_security SET totp_secret_sealed = NULL, totp_confirmed_at = NULL,
               totp_last_step = 0, recovery_generated_at = NULL WHERE user_id = $1",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM login_sessions WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE users SET remember_token = NULL WHERE id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM app_tokens WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM agent_tokens WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        commit_rights(tx).await?;
        Ok(())
    }

    async fn drop_recovery_without_factor(&self, user_id: i64) -> Result<()> {
        if !self.has_factor(user_id).await? {
            sqlx::query("DELETE FROM recovery_codes WHERE user_id = $1")
                .bind(user_id)
                .execute(&self.db)
                .await?;
        }
        Ok(())
    }
}
