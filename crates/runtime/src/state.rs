use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

use tokio::sync::Semaphore;

use crate::{
    audit::AuditSink,
    auth::Authorizer,
    error::{Error, Result},
    frame::Frame,
    gate::Gate,
    limits::Limits,
    platform::PlatformProvider,
    service::Room,
};

pub(crate) struct Core {
    pub(crate) limits: Limits,
    pub(crate) authorizer: Arc<dyn Authorizer>,
    pub(crate) audit: Arc<dyn AuditSink>,
    pub(crate) gate: Arc<Gate>,
    pub(crate) platform: Option<Arc<dyn PlatformProvider>>,
    frames: Mutex<HashMap<Arc<str>, Arc<Frame>>>,
    rooms: Mutex<HashMap<Arc<str>, Arc<Room>>>,
    live_stores: AtomicUsize,
    pub(crate) part_connections: Arc<Semaphore>,
}

pub(crate) fn too_many_parts() -> Error {
    Error::Unavailable("too many plugins with connections are running".into())
}

impl Core {
    pub(crate) fn new(
        limits: Limits,
        authorizer: Arc<dyn Authorizer>,
        audit: Arc<dyn AuditSink>,
        platform: Option<Arc<dyn PlatformProvider>>,
    ) -> Self {
        Self {
            gate: Gate::new(limits.clone()),
            part_connections: Arc::new(Semaphore::new(limits.max_part_connections)),
            limits,
            authorizer,
            audit,
            platform,
            frames: Mutex::default(),
            rooms: Mutex::default(),
            live_stores: AtomicUsize::new(0),
        }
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
            return Err(too_many_parts());
        }
        rooms.insert(store.clone(), room);
        Ok(Seated {
            core: self.clone(),
            store,
        })
    }

    pub(crate) fn has_free_seat(&self) -> bool {
        self.rooms().len() < self.limits.max_permanent_parts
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
