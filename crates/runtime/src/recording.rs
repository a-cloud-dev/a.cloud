use std::{sync::Arc, time::Duration};

use tokio::time::Instant;

use crate::{
    audit::{AuditSink, EntryRecord, HopRecord},
    auth::{EntryRequest, HopRequest, Provider},
    error::{Error, Result},
};

pub(crate) trait Subject {
    fn emit(&self, sink: &dyn AuditSink, outcome: Result<()>, duration: Duration, fuel_used: u64);
}

pub(crate) struct Hop {
    pub(crate) request: HopRequest,
    pub(crate) provider: Option<Provider>,
}

impl Subject for Hop {
    fn emit(&self, sink: &dyn AuditSink, outcome: Result<()>, duration: Duration, fuel_used: u64) {
        sink.record(HopRecord {
            request: self.request.clone(),
            provider: self.provider.clone(),
            outcome,
            duration,
            fuel_used,
        });
    }
}

impl Subject for EntryRequest {
    fn emit(&self, sink: &dyn AuditSink, outcome: Result<()>, duration: Duration, fuel_used: u64) {
        sink.record_entry(EntryRecord {
            request: self.clone(),
            outcome,
            duration,
            fuel_used,
        });
    }
}

pub(crate) struct Recording<S: Subject> {
    sink: Arc<dyn AuditSink>,
    deadline: Instant,
    started: Instant,
    pub(crate) subject: S,
    pub(crate) fuel_used: u64,
    recorded: bool,
}

impl<S: Subject> Recording<S> {
    pub(crate) fn new(sink: Arc<dyn AuditSink>, deadline: Instant, subject: S) -> Self {
        Self {
            sink,
            deadline,
            started: Instant::now(),
            subject,
            fuel_used: 0,
            recorded: false,
        }
    }

    pub(crate) fn finish(mut self, outcome: Result<()>) {
        self.emit(outcome);
    }

    fn emit(&mut self, outcome: Result<()>) {
        self.recorded = true;
        self.subject.emit(
            self.sink.as_ref(),
            outcome,
            self.started.elapsed(),
            self.fuel_used,
        );
    }
}

impl<S: Subject> Drop for Recording<S> {
    fn drop(&mut self) {
        if !self.recorded {
            let interrupted = if Instant::now() >= self.deadline {
                Error::Deadline
            } else {
                Error::Cancelled
            };
            self.emit(Err(interrupted));
        }
    }
}
