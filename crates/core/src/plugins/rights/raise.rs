use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use sqlx::PgTransaction;

const RAISED: &str = "SELECT revision FROM plugin_rights_revision
    WHERE current_setting('acloud.rights_raised', true) = pg_current_xact_id()::text";

#[derive(Clone, Copy, Debug)]
pub struct Raise {
    pub(super) revision: i64,
    pub(super) at: Instant,
}

type Noted = Arc<Mutex<Option<Raise>>>;

tokio::task_local! {
    static NOTED: Noted;
}

pub async fn noting_rights<T>(work: impl Future<Output = T>) -> (T, Option<Raise>) {
    let noted = Noted::default();
    let outcome = NOTED.scope(Arc::clone(&noted), work).await;
    let raise = *noted.lock().unwrap_or_else(PoisonError::into_inner);
    (outcome, raise)
}

pub(crate) async fn commit_rights(mut tx: PgTransaction<'_>) -> sqlx::Result<()> {
    sqlx::query("SET CONSTRAINTS ALL IMMEDIATE")
        .execute(&mut *tx)
        .await?;
    let raised: Option<i64> = sqlx::query_scalar(RAISED).fetch_optional(&mut *tx).await?;
    tx.commit().await?;
    if let Some(revision) = raised {
        let at = Instant::now();
        let _ = NOTED.try_with(|noted| {
            *noted.lock().unwrap_or_else(PoisonError::into_inner) = Some(Raise { revision, at });
        });
    }
    Ok(())
}
