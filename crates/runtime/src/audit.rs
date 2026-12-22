use std::time::Duration;

use crate::{
    auth::{EntryRequest, HopRequest, Provider},
    error::Error,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HopRecord {
    pub request: HopRequest,
    pub provider: Option<Provider>,
    pub outcome: Result<(), Error>,
    pub duration: Duration,
    pub fuel_used: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryRecord {
    pub request: EntryRequest,
    pub outcome: Result<(), Error>,
    pub duration: Duration,
    pub fuel_used: u64,
}

pub trait AuditSink: Send + Sync + 'static {
    fn record(&self, hop: HopRecord);

    fn record_entry(&self, entry: EntryRecord);
}
