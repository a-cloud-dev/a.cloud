use crate::error::Result;
use crate::{Cloud, OWNER_CONNECTIONS};
use acloud_store::Limits;
use sqlx::PgConnection;

const LISTENERS: u32 = 2;
const MIGRATOR: u32 = 1;
const LOCK_OF_A_MIGRATION: u32 = 1;
const LOCKS_OF_THE_SWEEP: u32 = 2;
const ACCEPTED: &str = "SELECT current_setting('max_connections')::int4
    - current_setting('superuser_reserved_connections')::int4
    - coalesce(current_setting('reserved_connections', true), '0')::int4";

pub fn most_connections(requests: u32, sessions: u32) -> usize {
    let pools = requests + sessions + OWNER_CONNECTIONS;
    let single = LISTENERS + MIGRATOR + LOCK_OF_A_MIGRATION + LOCKS_OF_THE_SWEEP;
    (pools + single) as usize + Limits::default().max_open
}

pub(crate) async fn accepted(c: &mut PgConnection) -> Result<usize> {
    let accepted: i32 = sqlx::query_scalar(ACCEPTED).fetch_one(c).await?;
    Ok(usize::try_from(accepted).unwrap_or(0))
}

impl Cloud {
    pub async fn accepted_connections(&self) -> Result<usize> {
        accepted(&mut *self.db.acquire().await?).await
    }
}
