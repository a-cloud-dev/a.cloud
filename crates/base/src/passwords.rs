use bcrypt::Version;
use sqlx::{PgConnection, PgPool};

use crate::{Error, Result, settings};

const BCRYPT_COST: u32 = 12;
const FRAMEWORK_VERSION: Version = Version::TwoY;
pub const MIN_PASSWORD_LENGTH: usize = 10;
pub const MIN_FLOOR_LENGTH: usize = 8;
pub const MAX_MINIMUM_LENGTH: usize = 64;
const MAX_BCRYPT_BYTES: usize = 72;
pub const MINIMUM_KEY: &str = "password_min_length";
pub const RULE_UNREAD: &str = "the cloud cannot be reached just now, nothing was changed";

pub async fn minimum_length(c: &mut PgConnection) -> Result<usize> {
    let stored = settings(c, &[MINIMUM_KEY]).await?;
    let length = stored
        .get(MINIMUM_KEY)
        .and_then(|text| text.trim().parse::<usize>().ok());
    Ok(length.map_or(MIN_PASSWORD_LENGTH, |length| {
        length.clamp(MIN_FLOOR_LENGTH, MAX_MINIMUM_LENGTH)
    }))
}

pub fn unread_rule(error: Error) -> Error {
    tracing::warn!(%error, "the password rule cannot be read, so no new password is taken");
    Error::invalid("password", RULE_UNREAD)
}

async fn rule(db: &PgPool) -> Result<usize> {
    minimum_length(&mut *db.acquire().await?).await
}

pub async fn hash_new_password(db: &PgPool, password: String) -> Result<String> {
    let minimum = rule(db).await.map_err(unread_rule)?;
    hash_password(minimum, password).await
}

pub async fn verify_hash(password: String, hash: String) -> Result<bool> {
    if !hash.starts_with("$2") {
        return Ok(false);
    }
    Ok(
        tokio::task::spawn_blocking(move || bcrypt::verify(password, &hash))
            .await
            .map_err(|_| Error::WorkerStopped)??,
    )
}

pub async fn hash_password(minimum: usize, password: String) -> Result<String> {
    if password.chars().count() < minimum {
        return Err(Error::invalid(
            "password",
            format!("use at least {minimum} characters"),
        ));
    }
    if password.len() > MAX_BCRYPT_BYTES {
        return Err(Error::invalid(
            "password",
            format!("use at most {MAX_BCRYPT_BYTES} bytes"),
        ));
    }
    Ok(
        tokio::task::spawn_blocking(move || bcrypt::hash_with_result(password, BCRYPT_COST))
            .await
            .map_err(|_| Error::WorkerStopped)??
            .format_for_version(FRAMEWORK_VERSION),
    )
}
