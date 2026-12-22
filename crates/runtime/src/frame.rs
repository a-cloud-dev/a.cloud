use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU32, Ordering},
};

use tokio::time::Instant;

use crate::{
    auth::HopRequest,
    error::{Error, Resource, Result},
    generation::GenerationData,
    platform::SessionSlot,
    types::{Caller, Digest, PluginId},
};

pub(crate) struct Chain {
    pub(crate) caller: Caller,
    pub(crate) generation: Arc<GenerationData>,
    pub(crate) deadline: Instant,
    hops: AtomicU32,
    failure: OnceLock<Error>,
}

impl Chain {
    pub(crate) fn new(caller: Caller, generation: Arc<GenerationData>, deadline: Instant) -> Self {
        Self {
            caller,
            generation,
            deadline,
            hops: AtomicU32::new(0),
            failure: OnceLock::new(),
        }
    }

    pub(crate) fn fail(&self, error: Error) {
        let _first = self.failure.set(error);
    }

    pub(crate) fn failure(&self) -> Option<Error> {
        self.failure.get().cloned()
    }

    pub(crate) fn take_hop(&self, max: u32) -> Result<()> {
        if self.hops.fetch_add(1, Ordering::Relaxed) >= max {
            return Err(Error::Budget(Resource::Hops));
        }
        Ok(())
    }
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
