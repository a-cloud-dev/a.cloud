use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use sqlx::{PgConnection, PgTransaction};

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
    let raised = raised_by(&mut tx).await?;
    tx.commit().await?;
    note(raised);
    Ok(())
}

pub(crate) async fn commit_rights_of(mut tx: acloud_base::Tx) -> crate::Result<()> {
    let raised = raised_by(tx.conn().await?).await?;
    tx.commit().await?;
    note(raised);
    Ok(())
}

async fn raised_by(connection: &mut PgConnection) -> sqlx::Result<Option<i64>> {
    sqlx::query("SET CONSTRAINTS ALL IMMEDIATE")
        .execute(&mut *connection)
        .await?;
    sqlx::query_scalar(RAISED).fetch_optional(connection).await
}

fn note(raised: Option<i64>) {
    if let Some(revision) = raised {
        let at = Instant::now();
        let _ = NOTED.try_with(|noted| {
            *noted.lock().unwrap_or_else(PoisonError::into_inner) = Some(Raise { revision, at });
        });
    }
}
