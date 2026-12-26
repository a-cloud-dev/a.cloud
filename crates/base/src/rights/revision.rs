use sqlx::PgConnection;

use super::CHANNEL_RIGHTS;
use crate::Result;

const ADVANCE: &str = "WITH raised AS (
        UPDATE plugin_rights_revision SET revision = revision + 1 RETURNING revision
    ) SELECT pg_notify($1, revision::text) FROM raised";

pub async fn advance(c: &mut PgConnection) -> Result<()> {
    sqlx::query(ADVANCE).bind(CHANNEL_RIGHTS).execute(c).await?;
    Ok(())
}
