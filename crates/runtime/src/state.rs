use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

use crate::{
    audit::AuditSink, auth::Authorizer, frame::Frame, gate::Gate, limits::Limits,
    platform::PlatformProvider,
};

pub(crate) struct Core {
    pub(crate) limits: Limits,
    pub(crate) authorizer: Arc<dyn Authorizer>,
    pub(crate) audit: Arc<dyn AuditSink>,
    pub(crate) gate: Arc<Gate>,
    pub(crate) platform: Option<Arc<dyn PlatformProvider>>,
    frames: Mutex<HashMap<Arc<str>, Arc<Frame>>>,
    live_stores: AtomicUsize,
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
            limits,
            authorizer,
            audit,
            platform,
            frames: Mutex::default(),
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
