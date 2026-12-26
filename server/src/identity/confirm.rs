use acloud_base::secret::unix_now;
use laravel::session::Session;

use crate::http::Failure;

pub const CONFIRMED_KEY: &str = "identity.confirmed";
pub const WINDOW_SECONDS: i64 = 300;

pub fn mark(session: &Session) {
    session.put(CONFIRMED_KEY, unix_now());
}

pub fn is_fresh(session: &Session) -> bool {
    session
        .get::<i64>(CONFIRMED_KEY)
        .is_some_and(|at| unix_now() - at <= WINDOW_SECONDS)
}

pub fn require(session: &Session) -> Result<(), Failure> {
    if is_fresh(session) {
        return Ok(());
    }
    Err(Failure::invalid("confirmation", "confirmation_required"))
}
