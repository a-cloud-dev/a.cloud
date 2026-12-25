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
}

impl<F: Future> Paced<F> {
    pub(super) fn new(work: F, budgets: [Arc<Budget>; 2]) -> Self {
        Self {
            work: Box::pin(work),
            rest: None,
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
        let budgets = self.budgets.iter();
        let until = budgets.filter_map(|budget| budget.spent_until(spent)).max();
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
        assert!(computed < Duration::from_millis(400), "{computed:?}");
    }
}
