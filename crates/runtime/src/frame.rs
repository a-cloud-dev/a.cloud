use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicU32, Ordering},
};

use tokio::time::Instant;
use wash_runtime::engine::guest_memory::GuestMemoryBudget;

use crate::{
    auth::HopRequest,
    error::{Error, Resource, Result},
    generation::GenerationData,
    platform::SessionSlot,
    types::{Caller, Digest, PluginId},
    warm::Warm,
};

pub(crate) struct Chain {
    pub(crate) caller: Caller,
    pub(crate) files: Vec<String>,
    pub(crate) generation: Arc<GenerationData>,
    pub(crate) deadline: Instant,
    hops: AtomicU32,
    platform_calls: AtomicU32,
    pub(crate) warm: Warm,
    pub(crate) memory: Arc<GuestMemoryBudget>,
    failure: Mutex<Option<Error>>,
}

impl Chain {
    pub(crate) fn new(
        caller: Caller,
        generation: Arc<GenerationData>,
        deadline: Instant,
        memory: Arc<GuestMemoryBudget>,
    ) -> Self {
        Self {
            caller,
            files: Vec::new(),
            generation,
            deadline,
            hops: AtomicU32::new(0),
            platform_calls: AtomicU32::new(0),
            warm: Warm::default(),
            memory,
            failure: Mutex::default(),
        }
    }

    pub(crate) fn with_files(self, files: Vec<String>) -> Self {
        Self { files, ..self }
    }

    pub(crate) fn fail(&self, error: Error) {
        self.held_failure().get_or_insert(error);
    }

    pub(crate) fn failure(&self) -> Option<Error> {
        self.held_failure().clone()
    }

    pub(crate) fn forget_failure(&self) {
        *self.held_failure() = None;
    }

    fn held_failure(&self) -> MutexGuard<'_, Option<Error>> {
        self.failure.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn take_hop(&self, max: u32) -> Result<()> {
        take(&self.hops, max, Resource::Hops)
    }

    pub(crate) fn take_platform_call(&self, max: u32) -> Result<()> {
        take(&self.platform_calls, max, Resource::PlatformCalls)
    }
}

fn take(counter: &AtomicU32, max: u32, resource: Resource) -> Result<()> {
    counter
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
            (used < max).then_some(used + 1)
        })
        .map(|_| ())
        .map_err(|_| Error::Budget(resource))
}

#[derive(Clone)]
pub(crate) struct Frame {
    pub(crate) chain: Arc<Chain>,
    pub(crate) plugin: PluginId,
    pub(crate) digest: Digest,
    pub(crate) path: Vec<PluginId>,
    pub(crate) session: SessionSlot,
}

impl Frame {
    pub(crate) fn root(chain: Arc<Chain>, plugin: PluginId, digest: Digest) -> Self {
        Self {
            chain,
            path: vec![plugin.clone()],
            plugin,
            digest,
            session: SessionSlot::default(),
        }
    }

    pub(crate) fn child(&self, plugin: PluginId, digest: Digest) -> Self {
        let mut path = self.path.clone();
        path.push(plugin.clone());
        Self {
            chain: self.chain.clone(),
            plugin,
            digest,
            path,
            session: SessionSlot::default(),
        }
    }

    pub(crate) fn hop(&self, interface: &str, function: &str) -> HopRequest {
        HopRequest {
            caller: self.chain.caller.clone(),
            generation: self.chain.generation.id.clone(),
            consumer: self.plugin.clone(),
            consumer_digest: self.digest.clone(),
            interface: interface.to_owned(),
            function: function.to_owned(),
            chain: self.path.clone(),
        }
    }
}
