use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use arc_swap::ArcSwapOption;
use tokio::sync::watch;
use tokio::time::{sleep, sleep_until, timeout_at};

pub const WITHDRAWN_WITHIN: Duration = Duration::from_secs(4);
const TRUSTED: Duration = Duration::from_secs(3);
const ASK_AGAIN: Duration = Duration::from_millis(250);
const CLOSING: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug)]
pub(super) struct Proven {
    pub(super) revision: i64,
    since: Instant,
    since_wall: SystemTime,
}

impl Proven {
    pub(super) fn asked_now() -> impl FnOnce(i64) -> Self {
        let (since, since_wall) = (Instant::now(), SystemTime::now());
        move |revision| Self {
            revision,
            since,
            since_wall,
        }
    }

    pub(super) fn is_current(&self) -> bool {
        self.since.elapsed() < TRUSTED
            && self
                .since_wall
                .elapsed()
                .is_ok_and(|passed| passed < TRUSTED)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Proof(Arc<watch::Sender<Option<Proven>>>);

impl Proof {
    pub(super) fn show(&self, proven: Option<Proven>) {
        self.0.send_replace(proven);
    }

    fn current(&self) -> Option<Proven> {
        self.0.borrow().filter(Proven::is_current)
    }

    #[must_use]
    pub fn revision(&self) -> Option<i64> {
        self.current().map(|proven| proven.revision)
    }

    #[must_use]
    pub fn standing(&self) -> Standing {
        Standing {
            proof: self.clone(),
            confirmed: None,
        }
    }

    #[must_use]
    pub fn standing_since(&self, revision: Option<i64>) -> Standing {
        Standing {
            proof: self.clone(),
            confirmed: Some(Confirmed {
                revision,
                since: Instant::now(),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Confirmed {
    revision: Option<i64>,
    since: Instant,
}

#[derive(Debug)]
pub struct Standing {
    proof: Proof,
    confirmed: Option<Confirmed>,
}

impl Standing {
    pub async fn until_in_doubt(&mut self) {
        let mut proofs = self.proof.0.subscribe();
        loop {
            let Some(confirmed) = &mut self.confirmed else {
                return;
            };
            if let Some(proven) = self.proof.current() {
                if confirmed.revision != Some(proven.revision) {
                    return;
                }
                confirmed.since = confirmed.since.max(proven.since);
            }
            let doubtful = confirmed.since + TRUSTED;
            if Instant::now() >= doubtful {
                return;
            }
            tokio::select! {
                _ = proofs.changed() => {}
                () = sleep_until(doubtful.into()) => {}
            }
        }
    }

    pub async fn confirm<T, E, F>(&mut self, question: impl Fn() -> F) -> Option<T>
    where
        E: std::fmt::Display,
        F: Future<Output = Result<T, E>>,
    {
        let begun = self.confirmed.map_or_else(Instant::now, |last| last.since);
        let deadline = begun + WITHDRAWN_WITHIN - CLOSING;
        loop {
            let revision = self.proof.revision();
            let since = Instant::now();
            match timeout_at(deadline.into(), question()).await {
                Ok(Ok(answer)) => {
                    self.confirmed = Some(Confirmed { revision, since });
                    return Some(answer);
                }
                Ok(Err(error)) if Instant::now() + ASK_AGAIN < deadline => {
                    tracing::warn!(%error, "a right could not be confirmed, asking again");
                    sleep(ASK_AGAIN).await;
                }
                Ok(Err(_)) | Err(_) => {
                    self.confirmed = None;
                    return None;
                }
            }
        }
    }
}

pub(crate) struct Kept<T> {
    proof: Proof,
    value: Arc<ArcSwapOption<(i64, Arc<T>)>>,
}

impl<T> Clone for Kept<T> {
    fn clone(&self) -> Self {
        Self {
            proof: self.proof.clone(),
            value: Arc::clone(&self.value),
        }
    }
}

impl<T> std::fmt::Debug for Kept<T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Kept").finish_non_exhaustive()
    }
}

impl<T> Kept<T> {
    pub(crate) fn under(proof: Proof) -> Self {
        Self {
            proof,
            value: Arc::default(),
        }
    }

    pub(crate) fn proven(&self) -> Option<i64> {
        self.proof.revision()
    }

    pub(crate) fn current(&self) -> Option<Arc<T>> {
        let revision = self.proven()?;
        let kept = self.value.load();
        kept.as_ref()
            .filter(|kept| kept.0 == revision)
            .map(|kept| Arc::clone(&kept.1))
    }

    pub(crate) fn keep(&self, revision: Option<i64>, value: &Arc<T>) {
        if let Some(revision) = revision {
            self.value
                .store(Some(Arc::new((revision, Arc::clone(value)))));
        }
    }

    pub(crate) fn forget(&self) {
        self.value.store(None);
    }
}
