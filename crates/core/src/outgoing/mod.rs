mod address;
mod queue;
mod server;

use sqlx::PgPool;

pub use address::{ParsedAddress, parse_address};
pub use queue::{Attempt, Due, MAX_ATTEMPTS, Reply};
pub use server::OutgoingServer;

#[derive(Clone)]
pub struct Outgoing {
    db: PgPool,
}

impl Outgoing {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }
}
