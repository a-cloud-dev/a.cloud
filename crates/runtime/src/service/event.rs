use wasmtime::component::{ComponentType, Lift, Lower};

use super::outward::{Failure, Finding};

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub(crate) struct Arrival {
    pub(crate) connection: u64,
    pub(crate) port: String,
    pub(crate) peer: String,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub(crate) struct Chunk {
    pub(crate) connection: u64,
    pub(crate) bytes: Vec<u8>,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub(crate) struct Ending {
    pub(crate) connection: u64,
    pub(crate) reason: String,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub(crate) struct News {
    pub(crate) connection: u64,
    pub(crate) name: String,
    pub(crate) text: String,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub(crate) struct Outcome {
    pub(crate) step: u64,
    pub(crate) answer: Result<Vec<u8>, String>,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub(crate) struct Entry {
    pub(crate) connection: u64,
    pub(crate) person: Option<String>,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub(crate) struct Opening {
    pub(crate) connection: u64,
    pub(crate) peer: Result<String, Failure>,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub(crate) struct Findings {
    pub(crate) lookup: u64,
    pub(crate) answer: Result<Option<Finding>, Failure>,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(variant)]
pub(crate) enum Event {
    #[component(name = "arrived")]
    Arrived(Arrival),
    #[component(name = "received")]
    Received(Chunk),
    #[component(name = "sent")]
    Sent(u64),
    #[component(name = "secured")]
    Secured(u64),
    #[component(name = "closed")]
    Closed(Ending),
    #[component(name = "told")]
    Told(News),
    #[component(name = "missed")]
    Missed(u64),
    #[component(name = "answered")]
    Answered(Outcome),
    #[component(name = "signed-in")]
    SignedIn(Entry),
    #[component(name = "stopping")]
    Stopping(u64),
    #[component(name = "opened")]
    Opened(Opening),
    #[component(name = "found")]
    Found(Findings),
}

impl Event {
    pub(crate) fn is_data_of(&self, line: u64) -> bool {
        matches!(self, Self::Received(chunk) if chunk.connection == line)
    }
}
