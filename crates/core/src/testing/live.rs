use sqlx::PgExecutor;

use crate::Result;
use crate::capabilities::LIVE_ROOMS;

pub async fn forget_member(db: impl PgExecutor<'_>, member: &str) -> Result<()> {
    sqlx::query("DELETE FROM plugin_live_members WHERE member = $1")
        .bind(member)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn lose_room_notices(db: impl PgExecutor<'_>) -> Result<()> {
    sqlx::query("SELECT pg_notify($1, '')")
        .bind(LIVE_ROOMS)
        .execute(db)
        .await?;
    Ok(())
}
