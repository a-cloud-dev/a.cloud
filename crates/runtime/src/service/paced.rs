use std::{
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll},
    time::Duration,
};

use tokio::time::{Instant, Sleep, sleep_until};

pub(super) struct Budget {
    allowed: Duration,
    span: Duration,
    window: Mutex<(Instant, Duration)>,
}

impl Budget {
    pub(super) fn new(allowed: Duration, span: Duration) -> Arc<Self> {
        Arc::new(Self {
            allowed,
            span,
            window: Mutex::new((Instant::now(), Duration::ZERO)),
        })
    }

    fn spent_until(&self, time: Duration) -> Option<Instant> {
        let now = Instant::now();
        let mut window = self.window.lock().unwrap_or_else(PoisonError::into_inner);
        let (since, used) = &mut *window;
        if now.duration_since(*since) >= self.span {
            *since = now;
            *used = Duration::ZERO;
        }
        *used += time;
        (*used >= self.allowed).then(|| *since + self.span)
    }
}

pub(super) struct Paced<F> {
    work: Pin<Box<F>>,
    rest: Option<Pin<Box<Sleep>>>,
    budgets: [Arc<Budget>; 2],
    little: Arc<Budget>,
}

const LITTLE_OF_A_SPAN: u32 = 20;

impl<F: Future> Paced<F> {
    pub(super) fn new(work: F, budgets: [Arc<Budget>; 2]) -> Self {
        let span = budgets[1].span;
        Self {
            work: Box::pin(work),
            rest: None,
            little: Budget::new(span / LITTLE_OF_A_SPAN, span),
            budgets,
        }
    }

    fn has_rested(&mut self, context: &mut Context<'_>) -> bool {
        let Some(rest) = &mut self.rest else {
            return true;
        };
        if rest.as_mut().poll(context).is_pending() {
            return false;
        }
        self.rest = None;
        true
    }
}

impl<F: Future> Future for Paced<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<F::Output> {
        if !self.has_rested(context) {
            return Poll::Pending;
        }
        let begun = Instant::now();
        let polled = self.work.as_mut().poll(context);
        let spent = begun.elapsed();
        let is_little = self.little.spent_until(spent).is_none();
        let [own, shared] = &self.budgets;
        let shared = shared.spent_until(spent).filter(|_| !is_little);
        let until = own.spent_until(spent).max(shared);
        if let Some(until) = until.filter(|_| polled.is_pending()) {
            self.rest = Some(Box::pin(sleep_until(until)));
            if self.has_rested(context) {
                context.waker().wake_by_ref();
            }
        }
        polled
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    const SLICE: Duration = Duration::from_millis(2);

    async fn busy(slices: Arc<AtomicU64>) {
        loop {
            let begun = std::time::Instant::now();
            while begun.elapsed() < SLICE {
                std::hint::spin_loop();
            }
            slices.fetch_add(1, Ordering::Relaxed);
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn parts_that_share_a_bound_compute_no_more_together_than_it_says() {
        let slices = Arc::new(AtomicU64::new(0));
        let span = Duration::from_millis(200);
        let most_in_a_span = Duration::from_millis(70);
        let begun = Instant::now();
        let together = Budget::new(Duration::from_millis(20), span);
        let parts: Vec<_> = (0..4)
            .map(|_| {
                let own = Budget::new(span, span);
                tokio::spawn(Paced::new(busy(slices.clone()), [own, together.clone()]))
            })
            .collect();

        tokio::time::sleep(span * 5).await;
        parts.iter().for_each(|part| part.abort());

        let computed = SLICE * u32::try_from(slices.load(Ordering::Relaxed)).unwrap();
        assert!(computed > Duration::ZERO);
        let spans = begun.elapsed().div_duration_f64(span).ceil();
        assert!(
            computed < most_in_a_span.mul_f64(spans + 1.0),
            "{computed:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_part_that_computes_little_does_not_wait_for_busy_ones() {
        let span = Duration::from_secs(60);
        let together = Budget::new(Duration::from_millis(20), span);
        let paced = |slices: &Arc<AtomicU64>| {
            let budgets = [Budget::new(span, span), together.clone()];
            tokio::spawn(Paced::new(busy(slices.clone()), budgets))
        };
        let hogs = [paced(&Arc::default()), paced(&Arc::default())];
        tokio::time::sleep(Duration::from_millis(500)).await;

        let polite = async {
            for _ in 0..100 {
                tokio::task::yield_now().await;
            }
        };
        let budgets = [Budget::new(span, span), together.clone()];
        let done = tokio::spawn(Paced::new(polite, budgets));
        let done = tokio::time::timeout(span / 2, done).await;

        hogs.iter().for_each(|hog| hog.abort());
        assert!(done.is_ok(), "the polite part waits for the busy ones");
    }
}
