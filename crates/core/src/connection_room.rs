use crate::capabilities::sql::SqlLimits;
use crate::error::Result;
use crate::{Cloud, OWNER_CONNECTIONS};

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
    (pools + single) as usize + SqlLimits::default().max_open
}

impl Cloud {
    pub async fn accepted_connections(&self) -> Result<usize> {
        let accepted: i32 = sqlx::query_scalar(ACCEPTED).fetch_one(&self.db).await?;
        Ok(usize::try_from(accepted).unwrap_or(0))
    }
}
