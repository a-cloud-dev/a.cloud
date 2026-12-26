mod address;
mod queue;
mod server;

use sqlx::{PgConnection, PgPool};

pub use address::{ParsedAddress, parse_address};
pub use queue::{Attempt, Due, MAX_ATTEMPTS, NewMessage, Reply, cancel, fail_overdue, put};
pub use server::OutgoingServer;

#[derive(Clone)]
pub struct Outgoing {
    db: PgPool,
}

impl Outgoing {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }
}

pub const FORGET: &str = "DELETE FROM outgoing_messages WHERE plugin_id = $1";

pub async fn forget(c: &mut PgConnection, app: &str) -> crate::Result<()> {
    sqlx::query(FORGET).bind(app).execute(c).await?;
    Ok(())
}
