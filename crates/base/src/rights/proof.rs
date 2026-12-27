use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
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

    #[cfg(test)]
    pub(super) fn before(age: Duration) -> Self {
        let now = Self::asked_now()(1);
        Self {
            since: now.since.checked_sub(age).unwrap_or(now.since),
            since_wall: now.since_wall - age,
            ..now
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
                since: self.known_since(revision),
            }),
        }
    }

    fn known_since(&self, revision: Option<i64>) -> Instant {
        let now = Instant::now();
        if revision.is_none() {
            return now;
        }
        self.current()
            .filter(|proven| Some(proven.revision) == revision)
            .map_or_else(
                || now.checked_sub(TRUSTED).unwrap_or(now),
                |proven| proven.since,
            )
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    revision: Option<i64>,
    forgotten: u64,
}

impl Moment {
    #[must_use]
    pub const fn at(self, revision: i64) -> Self {
        Self {
            revision: Some(revision),
            ..self
        }
    }
}

pub struct Kept<T> {
    proof: Proof,
    forgotten: Arc<AtomicU64>,
    value: Arc<ArcSwapOption<(Moment, Arc<T>)>>,
}

impl<T> Clone for Kept<T> {
    fn clone(&self) -> Self {
        Self {
            proof: self.proof.clone(),
            forgotten: Arc::clone(&self.forgotten),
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
    #[must_use]
    pub fn under(proof: Proof) -> Self {
        Self {
            proof,
            forgotten: Arc::default(),
            value: Arc::default(),
        }
    }

    #[must_use]
    pub fn moment(&self) -> Moment {
        Moment {
            revision: self.proof.revision(),
            forgotten: self.forgotten.load(Ordering::SeqCst),
        }
    }

    #[must_use]
    pub fn current(&self) -> Option<Arc<T>> {
        let now = self.moment();
        now.revision?;
        let kept = self.value.load();
        kept.as_ref()
            .filter(|kept| kept.0 == now)
            .map(|kept| Arc::clone(&kept.1))
    }

    pub fn keep(&self, asked: Moment, value: &Arc<T>) {
        self.value.store(Some(Arc::new((asked, Arc::clone(value)))));
    }

    pub fn forget(&self) {
        self.forgotten.fetch_add(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEARLY_ALL_OF_IT: Duration = Duration::from_millis(2700);
    const SOON: Duration = Duration::from_secs(1);

    #[tokio::test]
    async fn what_an_old_proof_allowed_is_in_doubt_when_that_proof_runs_out() {
        let proof = Proof::default();
        proof.show(Some(Proven::before(NEARLY_ALL_OF_IT)));
        let mut standing = proof.standing_since(proof.revision());

        let doubt = tokio::time::timeout(SOON, standing.until_in_doubt());

        assert!(doubt.await.is_ok(), "it was trusted for longer");
    }

    #[tokio::test]
    async fn what_a_proof_allowed_that_is_gone_is_in_doubt_at_once() {
        let proof = Proof::default();
        let mut standing = proof.standing_since(Some(1));

        let doubt = tokio::time::timeout(SOON, standing.until_in_doubt());

        assert!(doubt.await.is_ok(), "it was trusted without a proof");
    }

    #[test]
    fn what_was_being_loaded_when_it_changed_is_not_kept() {
        let proof = Proof::default();
        proof.show(Some(Proven::asked_now()(1)));
        let kept = Kept::under(proof);
        let before = kept.moment();
        kept.forget();
        let after = kept.moment();
        kept.keep(after, &Arc::new("new"));

        kept.keep(before, &Arc::new("old"));

        assert_ne!(kept.current().as_deref(), Some(&"old"));
        kept.keep(after, &Arc::new("new"));
        assert_eq!(kept.current().as_deref(), Some(&"new"));
    }
}
