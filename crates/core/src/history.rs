use sqlx::PgConnection;
use sqlx::migrate::Migrator;

use crate::{Error, Result};

const EARLIER: &str = "this database belongs to an earlier version of a.cloud, so it was not started \
     and nothing in it was changed: set up a new a.cloud with an empty database, see docs/install.md";

pub(crate) async fn refuse_earlier(database: &mut PgConnection, ours: &Migrator) -> Result<()> {
    let has_history: bool =
        sqlx::query_scalar("SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
            .fetch_one(&mut *database)
            .await?;
    if !has_history {
        return Ok(());
    }
    let first: Option<(i64, Vec<u8>)> =
        sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations ORDER BY version LIMIT 1")
            .fetch_optional(database)
            .await?;
    let is_ours = first.is_none_or(|(version, checksum)| {
        ours.iter()
            .any(|one| one.version == version && *one.checksum == *checksum)
    });
    if is_ours {
        return Ok(());
    }
    Err(Error::invalid("database", EARLIER))
}
