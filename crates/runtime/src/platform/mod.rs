mod block;
mod dispatch;
mod handles;
mod spec;

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use wasmtime::component::Val;

use crate::{
    auth::HopRequest,
    types::{Caller, Digest, GenerationId, PluginId},
};

pub(crate) use block::link as link_block;
pub(crate) use dispatch::dispatch;
pub(crate) use handles::resource_type;
pub use spec::{PlatformInterface, WitError};
pub(crate) use spec::{answers_fault, check_imports};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind {
    Denied,
    NotFound,
    Invalid,
    Conflict,
    Limit,
    Unavailable,
}

impl std::fmt::Display for FaultKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.case())
    }
}

impl FaultKind {
    pub fn case(self) -> &'static str {
        match self {
            Self::Denied => "denied",
            Self::NotFound => "not-found",
            Self::Invalid => "invalid",
            Self::Conflict => "conflict",
            Self::Limit => "limit",
            Self::Unavailable => "unavailable",
        }
    }

    fn carries_message(self) -> bool {
        matches!(self, Self::Invalid | Self::Conflict | Self::Limit)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub kind: FaultKind,
    pub message: String,
}

impl Fault {
    pub fn new(kind: FaultKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub(crate) fn encode(&self) -> Val {
        let payload = self
            .kind
            .carries_message()
            .then(|| Box::new(Val::String(self.message.clone())));
        let case = Val::Variant(self.kind.case().to_owned(), payload);
        Val::Result(Err(Some(Box::new(case))))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub caller: Caller,
    pub generation: GenerationId,
    pub plugin: PluginId,
    pub digest: Digest,
    pub chain: Vec<PluginId>,
    pub files: Vec<String>,
}

impl From<&HopRequest> for Invocation {
    fn from(request: &HopRequest) -> Self {
        Self {
            caller: request.caller.clone(),
            generation: request.generation.clone(),
            plugin: request.consumer.clone(),
            digest: request.consumer_digest.clone(),
            chain: request.chain.clone(),
            files: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlatformRequest<'a> {
    pub interface: &'a str,
    pub function: &'a str,
    pub args: &'a [Val],
    pub block: Option<&'a [u8]>,
    pub remaining: Duration,
    pub max_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lent {
    pub content: String,
    pub size: u64,
    pub media_type: String,
}

pub type Naming = fn(&[Val]) -> Option<&str>;

#[async_trait]
pub trait PlatformSession: Send {
    async fn call(&mut self, request: PlatformRequest<'_>) -> Result<Option<Val>, Fault>;

    fn take_block(&mut self) -> Option<Vec<u8>> {
        None
    }

    fn holds_transaction(&self) -> bool {
        false
    }

    async fn lend(&mut self, _name: &str) -> Option<Lent> {
        None
    }

    async fn close(&mut self) {}
}

#[async_trait]
pub trait PlatformProvider: Send + Sync + 'static {
    fn interfaces(&self) -> &[PlatformInterface];

    async fn authorize(&self, invocation: &Invocation, interface: &str) -> Result<(), Fault>;

    fn session(&self, invocation: &Invocation) -> Box<dyn PlatformSession>;
}

pub(crate) type SessionSlot = Arc<tokio::sync::Mutex<Option<Box<dyn PlatformSession>>>>;

pub(crate) async fn holds_transaction(slot: &SessionSlot) -> bool {
    slot.lock()
        .await
        .as_ref()
        .is_some_and(|session| session.holds_transaction())
}

pub(crate) async fn lend(slot: &SessionSlot, name: &str) -> Option<Lent> {
    slot.lock().await.as_mut()?.lend(name).await
}

pub(crate) async fn close(slot: &SessionSlot) {
    let session = slot.lock().await.take();
    if let Some(mut session) = session {
        session.close().await;
    }
}
