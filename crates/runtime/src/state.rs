use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

use crate::{
    audit::AuditSink,
    auth::Authorizer,
    error::{Error, Limit, Result},
    frame::Frame,
    gate::Gate,
    limits::Limits,
    memory::Shares,
    platform::{Fault, FaultKind, PlatformProvider},
    roomy::Roomy,
    service::Room,
    service::Shared,
};

const NO_DATA: &str = "a connection has no data of its own: write a #[step] function and await it";

pub(crate) struct Core {
    pub(crate) limits: Limits,
    pub(crate) authorizer: Arc<dyn Authorizer>,
    pub(crate) audit: Arc<dyn AuditSink>,
    pub(crate) gate: Arc<Gate>,
    pub(crate) platform: Option<Arc<dyn PlatformProvider>>,
    frames: Mutex<HashMap<Arc<str>, Arc<Frame>>>,
    rooms: Mutex<HashMap<Arc<str>, Arc<Room>>>,
    live_stores: AtomicUsize,
    pub(crate) shared: Arc<Shared>,
    pub(crate) shares: Shares,
    pub(crate) roomy: Roomy,
}

impl Core {
    pub(crate) fn new(
        limits: Limits,
        authorizer: Arc<dyn Authorizer>,
        audit: Arc<dyn AuditSink>,
        platform: Option<Arc<dyn PlatformProvider>>,
    ) -> Self {
        let roomy = Roomy::default();
        Self {
            gate: Gate::new(limits.clone(), roomy.clone()),
            shared: Arc::new(Shared::new(&limits)),
            shares: Shares::new(&limits, roomy.clone()),
            roomy,
            limits,
            authorizer,
            audit,
            platform,
            frames: Mutex::default(),
            rooms: Mutex::default(),
            live_stores: AtomicUsize::new(0),
        }
    }

    pub(crate) fn missing_frame(&self, store: &str) -> Option<Fault> {
        let is_part = self.rooms().contains_key(store);
        is_part.then(|| Fault::new(FaultKind::Invalid, NO_DATA))
    }

    pub(crate) fn frame(&self, store: &str) -> Option<Arc<Frame>> {
        self.frames().get(store).cloned()
    }

    pub(crate) fn register(self: &Arc<Self>, store: Arc<str>, frame: Frame) -> Registered {
        self.frames().insert(store.clone(), Arc::new(frame));
        self.live_stores.fetch_add(1, Ordering::Relaxed);
        Registered {
            core: self.clone(),
            store,
        }
    }

    pub(crate) fn room(&self, store: &str) -> Option<Arc<Room>> {
        self.rooms().get(store).cloned()
    }

    pub(crate) fn seat(self: &Arc<Self>, store: Arc<str>, room: Arc<Room>) -> Result<Seated> {
        let mut rooms = self.rooms();
        if rooms.len() >= self.limits.max_permanent_parts {
            return Err(Error::Overloaded(Limit::Parts));
        }
        rooms.insert(store.clone(), room);
        Ok(Seated {
            core: self.clone(),
            store,
        })
    }

    pub(crate) fn room_for_a_part(&self) -> Result<()> {
        if self.rooms().len() >= self.limits.max_permanent_parts {
            return Err(Error::Overloaded(Limit::Parts));
        }
        let memory = &self.shared.memory;
        let needed = memory.cap() / self.limits.max_permanent_parts.max(1) as u64;
        if memory.in_use().saturating_add(needed) > memory.cap() {
            return Err(Error::Overloaded(Limit::PartMemory));
        }
        Ok(())
    }

    fn rooms(&self) -> MutexGuard<'_, HashMap<Arc<str>, Arc<Room>>> {
        self.rooms.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn live_stores(&self) -> usize {
        self.live_stores.load(Ordering::Relaxed)
    }

    fn frames(&self) -> MutexGuard<'_, HashMap<Arc<str>, Arc<Frame>>> {
        self.frames.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) struct Registered {
    core: Arc<Core>,
    store: Arc<str>,
}

impl Drop for Registered {
    fn drop(&mut self) {
        self.core.frames().remove(&self.store);
        self.core.live_stores.fetch_sub(1, Ordering::Relaxed);
    }
}

pub(crate) struct Seated {
    core: Arc<Core>,
    store: Arc<str>,
}

impl Drop for Seated {
    fn drop(&mut self) {
        self.core.rooms().remove(&self.store);
    }
}
