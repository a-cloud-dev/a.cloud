use std::{
    collections::{BTreeSet, HashMap},
    sync::{
        Arc, Mutex, PoisonError, Weak,
        atomic::{AtomicBool, Ordering},
    },
};

use wash_runtime::engine::{
    ctx::SharedCtx,
    guest_memory::{GuestMemoryBudget, GuestMemoryMode, StoreMemoryLimiter},
};
use wasmtime::{ResourceLimiter, Store, component::Resource};

use crate::{
    error::{Error, Result},
    limits::Limits,
    roomy::Roomy,
    types::PluginId,
};

pub(crate) struct Shares {
    most: u64,
    all: u64,
    roomy: Roomy,
    of: Mutex<HashMap<PluginId, Weak<GuestMemoryBudget>>>,
}

impl Shares {
    pub(crate) fn new(limits: &Limits, roomy: Roomy) -> Self {
        Self {
            most: limits.max_plugin_memory_bytes as u64,
            all: limits.max_total_memory_bytes as u64,
            roomy,
            of: Mutex::default(),
        }
    }

    pub(crate) fn of(&self, plugin: &PluginId) -> Arc<GuestMemoryBudget> {
        let mut shares = self.of.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(share) = shares.get(plugin).and_then(Weak::upgrade) {
            return share;
        }
        shares.retain(|_, share| share.strong_count() > 0);
        let most = if self.roomy.has(plugin) {
            self.all
        } else {
            self.most
        };
        let share = Arc::new(GuestMemoryBudget::new(most, GuestMemoryMode::Enforce));
        shares.insert(plugin.clone(), Arc::downgrade(&share));
        share
    }

    pub(crate) fn begin_anew(&self, apps: &BTreeSet<Arc<str>>) {
        self.of
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|app, _| !apps.contains(app.as_str()));
    }
}

struct AllBudgets {
    store: StoreMemoryLimiter,
    group: StoreMemoryLimiter,
    process: StoreMemoryLimiter,
    refused: Arc<AtomicBool>,
    is_crowded: Arc<AtomicBool>,
    is_full: Arc<AtomicBool>,
}

impl AllBudgets {
    fn note(&self, granted: bool) -> bool {
        if !granted {
            self.refused.store(true, Ordering::Relaxed);
        }
        granted
    }
}

impl ResourceLimiter for AllBudgets {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let mut granted = self.store.memory_growing(current, desired, maximum)?;
        if granted && !self.group.memory_growing(current, desired, maximum)? {
            self.is_crowded.store(true, Ordering::Relaxed);
            return Ok(false);
        }
        if granted && !self.process.memory_growing(current, desired, maximum)? {
            self.is_full.store(true, Ordering::Relaxed);
            granted = false;
        }
        Ok(self.note(granted))
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.store.table_growing(current, desired, maximum)
    }
}

pub(crate) struct MemoryRefusal {
    refused: Arc<AtomicBool>,
    is_crowded: Arc<AtomicBool>,
    is_full: Arc<AtomicBool>,
}

impl MemoryRefusal {
    pub(crate) fn reset(&self) {
        self.refused.store(false, Ordering::Relaxed);
        self.is_crowded.store(false, Ordering::Relaxed);
        self.is_full.store(false, Ordering::Relaxed);
    }

    pub(crate) fn happened(&self) -> bool {
        self.refused.load(Ordering::Relaxed)
    }

    pub(crate) fn is_crowded(&self) -> bool {
        self.is_crowded.load(Ordering::Relaxed)
    }

    pub(crate) fn is_full(&self) -> bool {
        self.is_full.load(Ordering::Relaxed)
    }
}

pub(crate) fn limit(
    store: &mut Store<SharedCtx>,
    max_bytes: usize,
    group: &Arc<GuestMemoryBudget>,
) -> Result<MemoryRefusal> {
    let own = Arc::new(GuestMemoryBudget::new(
        max_bytes as u64,
        GuestMemoryMode::Enforce,
    ));
    let refused = Arc::new(AtomicBool::new(false));
    let is_crowded = Arc::new(AtomicBool::new(false));
    let is_full = Arc::new(AtomicBool::new(false));
    let data = store.data_mut();
    let process = std::mem::replace(&mut data.memory_limiter, own.limiter());
    let slot = data
        .table
        .push(AllBudgets {
            store: own.limiter(),
            group: group.limiter(),
            process,
            refused: refused.clone(),
            is_crowded: is_crowded.clone(),
            is_full: is_full.clone(),
        })
        .map_err(|error| Error::Unavailable(error.to_string()))?
        .rep();
    store.limiter(move |data: &mut SharedCtx| -> &mut dyn ResourceLimiter {
        match data
            .table
            .get_mut(&Resource::<AllBudgets>::new_borrow(slot))
        {
            Ok(both) => both,
            Err(_) => &mut data.memory_limiter,
        }
    });
    Ok(MemoryRefusal {
        refused,
        is_crowded,
        is_full,
    })
}
