use std::future::Future;
use std::sync::Arc;
use std::time::Instant;

use tokio::sync::Mutex;

use super::WITHDRAWN_WITHIN;
use crate::{Error, Result};

struct Load<S> {
    begun: Instant,
    ended: Instant,
    snapshot: Option<Arc<S>>,
}

pub struct Loads<S>(Arc<Mutex<Option<Load<S>>>>);

impl<S> Default for Loads<S> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<S> Clone for Loads<S> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<S> Load<S> {
    fn answers(&self, asked: Instant) -> Option<Result<Arc<S>>> {
        match &self.snapshot {
            Some(snapshot) => (asked < self.begun).then(|| Ok(Arc::clone(snapshot))),
            None => (asked < self.ended).then_some(Err(Error::Busy)),
        }
    }
}

impl<S> Loads<S> {
    pub async fn begun_after_now<F>(&self, load: impl FnOnce(Option<Arc<S>>) -> F) -> Result<Arc<S>>
    where
        F: Future<Output = Result<Arc<S>>>,
    {
        let asked = Instant::now();
        let mut last = self.0.lock().await;
        if let Some(answer) = last.as_ref().and_then(|load| load.answers(asked)) {
            return answer;
        }
        let known = last.as_ref().and_then(|load| load.snapshot.clone());
        let begun = Instant::now();
        let loaded = tokio::time::timeout(WITHDRAWN_WITHIN, load(known))
            .await
            .unwrap_or(Err(Error::Busy));
        *last = Some(Load {
            begun,
            ended: Instant::now(),
            snapshot: loaded.as_ref().ok().cloned(),
        });
        loaded
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    use futures_util::future::join_all;

    use super::*;

    const READING: Duration = Duration::from_millis(100);

    struct Source {
        state: AtomicU64,
        reads: AtomicU64,
        is_gone: bool,
    }

    impl Source {
        const fn new(is_gone: bool) -> Self {
            Self {
                state: AtomicU64::new(0),
                reads: AtomicU64::new(0),
                is_gone,
            }
        }

        async fn read(&self) -> Result<Arc<u64>> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            let state = self.state.load(Ordering::SeqCst);
            tokio::time::sleep(READING).await;
            if self.is_gone {
                return Err(Error::WorkerStopped);
            }
            Ok(Arc::new(state))
        }
    }

    #[tokio::test]
    async fn whoever_asks_while_a_load_is_reading_gets_the_next_one() {
        let (loads, source) = (Loads::default(), Source::new(false));
        let first = loads.begun_after_now(|_| source.read());
        let later = async {
            tokio::time::sleep(READING / 2).await;
            source.state.store(1, Ordering::SeqCst);
            loads.begun_after_now(|_| source.read()).await
        };

        let (first, later) = tokio::join!(first, later);

        assert_eq!(
            [*first.unwrap_or_default(), *later.unwrap_or_default()],
            [0, 1]
        );
    }

    #[tokio::test]
    async fn everyone_who_waits_shares_one_load() {
        let (loads, source) = (Loads::default(), Source::new(false));

        let answers = join_all((0..32).map(|_| loads.begun_after_now(|_| source.read()))).await;

        assert!(answers.iter().all(Result::is_ok));
        assert_eq!(source.reads.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_load_that_failed_refuses_everyone_who_waited_and_nobody_after() {
        let (loads, source) = (Loads::default(), Source::new(true));

        let answers = join_all((0..32).map(|_| loads.begun_after_now(|_| source.read()))).await;

        assert!(answers.iter().all(Result::is_err));
        assert_eq!(source.reads.load(Ordering::SeqCst), 1);
        assert!(
            loads
                .begun_after_now(|_| async { Ok(Arc::new(7)) })
                .await
                .is_ok()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_load_that_hangs_refuses_in_time_and_holds_nobody_up_after() {
        let loads = Loads::<u64>::default();
        let hangs = || loads.begun_after_now(|_| std::future::pending());

        let refused =
            tokio::time::timeout(WITHDRAWN_WITHIN + READING, join_all([hangs(), hangs()]));

        let refused = refused.await.unwrap_or_default();
        assert_eq!(refused.len(), 2, "still waiting");
        assert!(refused.iter().all(Result::is_err));
        assert!(
            loads
                .begun_after_now(|_| async { Ok(Arc::new(7)) })
                .await
                .is_ok()
        );
    }
}
