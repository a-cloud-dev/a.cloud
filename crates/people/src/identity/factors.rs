use acloud_base::{Attempts, Db, address_key};
use sqlx::PgPool;

use super::{Notices, recovery};
use crate::By;
use crate::guesses::{Guesses, Place};
use crate::sessions::{end_all_and_forget_keys, hold, put_back};
use acloud_base::rights::commit_rights;
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

const FAILURE_WINDOW: i64 = 15 * 60;
const CODES_FROM_ONE_PLACE: Attempts = Attempts::new(5, FAILURE_WINDOW);
const CODES: Attempts = Attempts::new(30, FAILURE_WINDOW);
const PASSWORDS: Attempts = Attempts::new(10, FAILURE_WINDOW);
const ONE_DAY: i64 = 86_400;
const CODES_OF_STRANGERS_A_DAY: Attempts = Attempts::new(100, ONE_DAY);
const WARNINGS_A_DAY: Attempts = Attempts::new(1, ONE_DAY);
const CODES_GUESSED: &str = "codes_guessed";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TotpState {
    pub sealed_secret: String,
    pub is_confirmed: bool,
}

#[derive(Clone)]
pub struct Factors {
    db: PgPool,
    base: Db,
}

pub enum Guess {
    Code {
        from_one_place: String,
        all: String,
        of_strangers: Option<String>,
    },
    Password(String),
}

impl Factors {
    pub fn new(db: PgPool) -> Self {
        Self {
            base: Db::new(db.clone()),
            db,
        }
    }

    pub async fn guess(&self, user_id: i64, address: &str) -> Result<Guess> {
        let places: Vec<Place> = Place::network(address).into_iter().collect();
        let is_stranger = !Guesses::new(self.db.clone())
            .has_signed_in_from(user_id, &places)
            .await?;
        let own = format!("2fa|{user_id}");
        let all = if is_stranger {
            strangers_key(user_id)
        } else {
            own.clone()
        };
        let from_one_place = format!("{own}|{}", address_key(address));
        CODES_FROM_ONE_PLACE
            .count(&self.base, &from_one_place)
            .await?;
        CODES.count(&self.base, &all).await?;
        let of_strangers = if is_stranger {
            Some(self.count_a_stranger(user_id).await?)
        } else {
            None
        };
        Ok(Guess::Code {
            from_one_place,
            all,
            of_strangers,
        })
    }

    async fn count_a_stranger(&self, user_id: i64) -> Result<String> {
        let key = day_key(user_id);
        match CODES_OF_STRANGERS_A_DAY.count(&self.base, &key).await {
            Ok(()) => Ok(key),
            Err(Error::Throttled) => {
                self.warn(user_id).await?;
                Err(Error::Throttled)
            }
            Err(error) => Err(error),
        }
    }

    async fn warn(&self, user_id: i64) -> Result<()> {
        let once = warned_key(user_id);
        match WARNINGS_A_DAY.count(&self.base, &once).await {
            Ok(()) => {
                Notices::new(self.db.clone())
                    .create(user_id, CODES_GUESSED, "{}")
                    .await
            }
            Err(Error::Throttled) => Ok(()),
            Err(error) => Err(error),
        }
    }

    pub async fn guess_password(&self, user_id: i64) -> Result<Guess> {
        let key = format!("pw|{user_id}");
        PASSWORDS.count(&self.base, &key).await?;
        Ok(Guess::Password(key))
    }

    pub async fn forgive(&self, guess: &Guess) -> Result<()> {
        match guess {
            Guess::Password(key) => Attempts::forget(&self.base, key).await,
            Guess::Code {
                from_one_place,
                all,
                of_strangers,
            } => {
                Attempts::forget(&self.base, from_one_place).await?;
                if let Some(key) = of_strangers {
                    Attempts::take_back(&self.base, key).await?;
                }
                Attempts::take_back(&self.base, all).await
            }
        }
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
        self.confirm_totp_staying(user_id, step, None).await
    }

    pub async fn confirm_totp_staying(
        &self,
        user_id: i64,
        step: i64,
        stays: Option<&str>,
    ) -> Result<Vec<String>> {
        let mut tx = self.db.begin().await?;
        let held = hold(&mut tx, user_id, stays).await?;
        let confirmed = sqlx::query(
            "UPDATE user_security SET totp_confirmed_at = $2, totp_last_step = $3
             WHERE user_id = $1 AND totp_secret_sealed IS NOT NULL AND totp_confirmed_at IS NULL",
        )
        .bind(user_id)
        .bind(unix_now())
        .bind(step)
        .execute(&mut *tx)
        .await?;
        if confirmed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        put_back(&mut tx, held).await?;
        tx.commit().await?;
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
        recovery::drop_without_factor(&self.db, user_id).await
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

    pub async fn reset_all(&self, by: &By<'_>, user_id: i64) -> Result<()> {
        let (mut tx, _) = by.begin_administering(&self.db).await?;
        end_all_and_forget_keys(&mut tx, user_id).await?;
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
        commit_rights(tx).await?;
        Ok(())
    }
}

fn strangers_key(user_id: i64) -> String {
    format!("2fa-strangers|{user_id}")
}

fn day_key(user_id: i64) -> String {
    format!("2fa-day|{user_id}")
}

fn warned_key(user_id: i64) -> String {
    format!("2fa-warned|{user_id}")
}

pub(crate) async fn lift_code_pause(base: &Db, user_id: i64) -> Result<()> {
    Attempts::forget(base, &strangers_key(user_id)).await?;
    Attempts::forget(base, &day_key(user_id)).await?;
    Attempts::forget(base, &warned_key(user_id)).await
}
