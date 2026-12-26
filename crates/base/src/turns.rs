use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

const MAX_IDLE: usize = 4096;

pub(crate) type Turn = Vec<OwnedMutexGuard<()>>;

#[derive(Clone, Debug, Default)]
pub(crate) struct Turns(Arc<Mutex<HashMap<i64, Arc<AsyncMutex<()>>>>>);

impl Turns {
    pub(crate) async fn wait(&self, sorted: &[i64]) -> Turn {
        let mut turn = Vec::with_capacity(sorted.len());
        for queue in self.queues(sorted) {
            turn.push(queue.lock_owned().await);
        }
        turn
    }

    fn queues(&self, accounts: &[i64]) -> Vec<Arc<AsyncMutex<()>>> {
        let mut queues = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if queues.len() > MAX_IDLE {
            queues.retain(|_, queue| Arc::strong_count(queue) > 1);
        }
        accounts
            .iter()
            .map(|account| Arc::clone(queues.entry(*account).or_default()))
            .collect()
    }
}
