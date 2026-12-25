use std::{
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};

use tokio::time::{Instant, Sleep, sleep_until};

pub(super) struct Paced<F> {
    work: Pin<Box<F>>,
    rest: Option<Pin<Box<Sleep>>>,
    allowed: Duration,
    span: Duration,
    since: Instant,
    used: Duration,
}

impl<F: Future> Paced<F> {
    pub(super) fn new(work: F, allowed: Duration, span: Duration) -> Self {
        Self {
            work: Box::pin(work),
            rest: None,
            allowed,
            span,
            since: Instant::now(),
            used: Duration::ZERO,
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
        self.since = Instant::now();
        self.used = Duration::ZERO;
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
        if begun.duration_since(self.since) >= self.span {
            self.since = begun;
            self.used = Duration::ZERO;
        }
        let polled = self.work.as_mut().poll(context);
        self.used += begun.elapsed();
        if polled.is_pending() && self.used >= self.allowed {
            self.rest = Some(Box::pin(sleep_until(self.since + self.span)));
            if self.has_rested(context) {
                context.waker().wake_by_ref();
            }
        }
        polled
    }
}
