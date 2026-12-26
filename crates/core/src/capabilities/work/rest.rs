use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use sqlx::postgres::PgListener;

use crate::capabilities::{Capabilities, CapabilityError};

const CHANNELS: [&str; 2] = ["acloud_plugin_work", "acloud_plugin_rights"];
const LONGEST_REST: Duration = Duration::from_secs(30);
const RETRY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub(super) struct NextWork {
    at: Option<i64>,
    is_watching: bool,
}

#[derive(Debug, Clone, Copy)]
struct Rest {
    since: Instant,
    next: NextWork,
}

#[derive(Debug)]
pub struct WorkRest {
    longest: Duration,
    is_listening: AtomicBool,
    is_woken: AtomicBool,
    rest: Mutex<Option<Rest>>,
}

impl Default for WorkRest {
    fn default() -> Self {
        Self::at_most(LONGEST_REST)
    }
}

impl WorkRest {
    pub fn at_most(longest: Duration) -> Self {
        Self {
            longest,
            is_listening: AtomicBool::new(false),
            is_woken: AtomicBool::new(false),
            rest: Mutex::new(None),
        }
    }

    pub fn wake(&self) {
        self.is_woken.store(true, Ordering::SeqCst);
    }

    pub fn is_listening(&self) -> bool {
        self.is_listening.load(Ordering::SeqCst)
    }

    pub async fn follow(&self, capabilities: &Capabilities) {
        while !capabilities.db.is_closed() {
            let lost = self.listen(capabilities).await;
            self.is_listening.store(false, Ordering::SeqCst);
            match lost {
                Ok(()) => tracing::warn!("the channel that announces work was lost"),
                Err(error) => tracing::warn!(%error, "cannot follow the work"),
            }
            tokio::time::sleep(RETRY).await;
        }
    }

    async fn listen(&self, capabilities: &Capabilities) -> Result<(), sqlx::Error> {
        let mut listener = PgListener::connect_with(&capabilities.db).await?;
        listener.listen_all(CHANNELS).await?;
        self.wake();
        self.is_listening.store(true, Ordering::SeqCst);
        while listener.try_recv().await?.is_some() {
            self.wake();
        }
        Ok(())
    }

    pub async fn turn<E: From<CapabilityError>>(
        &self,
        capabilities: &Capabilities,
        (scope, now): (&str, i64),
        look: impl Future<Output = Result<(), E>>,
    ) -> Result<(), E> {
        if self.is_resting(now) && !self.has_changed_files(capabilities, scope, now).await {
            return Ok(());
        }
        self.set(None);
        self.is_woken.store(false, Ordering::SeqCst);
        look.await?;
        let next = capabilities.next_work(scope, now).await?;
        self.set(Some(Rest {
            since: Instant::now(),
            next,
        }));
        Ok(())
    }

    fn is_resting(&self, now: i64) -> bool {
        self.is_listening()
            && !self.is_woken.load(Ordering::SeqCst)
            && self.current().is_some_and(|rest| {
                rest.since.elapsed() < self.longest && rest.next.at.is_none_or(|at| at > now)
            })
    }

    async fn has_changed_files(&self, capabilities: &Capabilities, scope: &str, now: i64) -> bool {
        let is_watching = self.current().is_some_and(|rest| rest.next.is_watching);
        is_watching && capabilities.watch_files(scope, now).await
    }

    fn current(&self) -> Option<Rest> {
        *self.rest.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, rest: Option<Rest>) {
        *self.rest.lock().unwrap_or_else(PoisonError::into_inner) = rest;
    }
}
