use rand::Rng;
use sqlx::PgPool;

use super::policy::second_factor_applies_by_enrollment;
use acloud_base::secret::{digest, unix_now};
use acloud_base::{Error, Result};

pub const RECOVERY_CODE_COUNT: usize = 10;
const CODE_LENGTH: usize = 16;
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub(super) fn generate() -> Vec<String> {
    let mut random = rand::rng();
    (0..RECOVERY_CODE_COUNT)
        .map(|_| {
            (0..CODE_LENGTH)
                .map(|_| char::from(ALPHABET[random.random_range(0..ALPHABET.len())]))
                .collect()
        })
        .collect()
}

pub(super) fn normalize(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_uppercase())
        .collect()
}

pub(super) async fn drop_without_factor(db: &PgPool, user_id: i64) -> Result<()> {
    if !second_factor_applies_by_enrollment(db, user_id).await? {
        sqlx::query("DELETE FROM recovery_codes WHERE user_id = $1")
            .bind(user_id)
            .execute(db)
            .await?;
    }
    Ok(())
}

pub(super) async fn replace(db: &PgPool, user_id: i64, codes: &[String]) -> Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM recovery_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    for code in codes {
        sqlx::query("INSERT INTO recovery_codes (user_id, code_hash) VALUES ($1, $2)")
            .bind(user_id)
            .bind(digest(&normalize(code)).as_slice())
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "INSERT INTO user_security (user_id, recovery_generated_at) VALUES ($1, $2)
         ON CONFLICT (user_id) DO UPDATE SET recovery_generated_at = excluded.recovery_generated_at",
    )
    .bind(user_id)
    .bind(unix_now())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn consume(db: &PgPool, user_id: i64, code: &str) -> Result<()> {
    let normalized = normalize(code);
    if normalized.len() != CODE_LENGTH {
        return Err(Error::Unauthorized);
    }
    let used = sqlx::query(
        "UPDATE recovery_codes SET used_at = $3
         WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL",
    )
    .bind(user_id)
    .bind(digest(&normalized).as_slice())
    .bind(unix_now())
    .execute(db)
    .await?;
    if used.rows_affected() == 0 {
        return Err(Error::Unauthorized);
    }
    Ok(())
}

pub(super) async fn remaining(db: &PgPool, user_id: i64) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM recovery_codes WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?)
}
