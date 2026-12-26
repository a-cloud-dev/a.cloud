use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

use crate::Result;

const BUMP: &str = include_str!("../../sql/files/bump_chain.sql");

#[derive(Clone, Default)]
pub(crate) struct Gate {
    owners: Arc<Mutex<HashMap<i64, Arc<AsyncMutex<()>>>>>,
}

const MAX_GATES: usize = 4096;

impl Gate {
    pub(crate) async fn enter(&self, owner_ids: &[i64]) -> Vec<OwnedMutexGuard<()>> {
        let queues: Vec<Arc<AsyncMutex<()>>> = {
            let mut owners = self.owners.lock().unwrap_or_else(PoisonError::into_inner);
            if owners.len() > MAX_GATES {
                owners.retain(|_, queue| Arc::strong_count(queue) > 1);
            }
            owner_ids
                .iter()
                .map(|owner| Arc::clone(owners.entry(*owner).or_default()))
                .collect()
        };
        let mut guards = Vec::with_capacity(queues.len());
        for queue in queues {
            guards.push(queue.lock_owned().await);
        }
        guards
    }
}

pub(crate) struct Locked {
    pub tx: Transaction<'static, Postgres>,
    _turn: Vec<OwnedMutexGuard<()>>,
}

pub(crate) async fn bump(conn: &mut PgConnection, from_node: i64, size_delta: i64) -> Result<()> {
    sqlx::query(BUMP)
        .bind(from_node)
        .bind(size_delta)
        .execute(conn)
        .await?;
    Ok(())
}

pub(crate) async fn begin_owner(db: &PgPool, gate: &Gate, owner_id: i64) -> Result<Locked> {
    let turn = gate.enter(&[owner_id]).await;
    let mut tx = db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)::text")
        .bind(owner_id)
        .fetch_one(&mut *tx)
        .await?;
    Ok(Locked { tx, _turn: turn })
}
