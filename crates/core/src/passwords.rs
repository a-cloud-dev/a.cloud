use std::sync::atomic::{AtomicUsize, Ordering};

use bcrypt::Version;

use crate::{Error, Result};

const BCRYPT_COST: u32 = 12;
const FRAMEWORK_VERSION: Version = Version::TwoY;
pub const MIN_PASSWORD_LENGTH: usize = 10;
pub const MIN_FLOOR_LENGTH: usize = 8;
pub const MAX_MINIMUM_LENGTH: usize = 64;
static MINIMUM: AtomicUsize = AtomicUsize::new(MIN_PASSWORD_LENGTH);

pub fn minimum_length() -> usize {
    MINIMUM.load(Ordering::Relaxed)
}

pub(crate) fn set_minimum_length(length: usize) {
    MINIMUM.store(
        length.clamp(MIN_FLOOR_LENGTH, MAX_MINIMUM_LENGTH),
        Ordering::Relaxed,
    );
}
const MAX_BCRYPT_BYTES: usize = 72;

pub(crate) async fn verify_hash(password: String, hash: String) -> Result<bool> {
    if !hash.starts_with("$2") {
        return Ok(false);
    }
    Ok(
        tokio::task::spawn_blocking(move || bcrypt::verify(password, &hash))
            .await
            .map_err(|_| Error::WorkerStopped)??,
    )
}

pub(crate) async fn hash_password(password: String) -> Result<String> {
    let minimum = minimum_length();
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
