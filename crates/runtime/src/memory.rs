use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use wash_runtime::engine::{
    ctx::SharedCtx,
    guest_memory::{GuestMemoryBudget, GuestMemoryMode, StoreMemoryLimiter},
};
use wasmtime::{ResourceLimiter, Store, component::Resource};

use crate::error::{Error, Result};

struct BothBudgets {
    store: StoreMemoryLimiter,
    process: StoreMemoryLimiter,
    refused: Arc<AtomicBool>,
}

impl BothBudgets {
    fn note(&self, granted: bool) -> bool {
        if !granted {
            self.refused.store(true, Ordering::Relaxed);
        }
        granted
    }
}

impl ResourceLimiter for BothBudgets {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let granted = self.store.memory_growing(current, desired, maximum)?
            && self.process.memory_growing(current, desired, maximum)?;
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

pub(crate) struct MemoryRefusal(Arc<AtomicBool>);

impl MemoryRefusal {
    pub(crate) fn reset(&self) {
        self.0.store(false, Ordering::Relaxed);
    }

    pub(crate) fn happened(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

pub(crate) fn limit(store: &mut Store<SharedCtx>, max_bytes: usize) -> Result<MemoryRefusal> {
    let own = Arc::new(GuestMemoryBudget::new(
        max_bytes as u64,
        GuestMemoryMode::Enforce,
    ));
    let refused = Arc::new(AtomicBool::new(false));
    let data = store.data_mut();
    let process = std::mem::replace(&mut data.memory_limiter, own.limiter());
    let slot = data
        .table
        .push(BothBudgets {
            store: own.limiter(),
            process,
            refused: refused.clone(),
        })
        .map_err(|error| Error::Unavailable(error.to_string()))?
        .rep();
    store.limiter(move |data: &mut SharedCtx| -> &mut dyn ResourceLimiter {
        match data
            .table
            .get_mut(&Resource::<BothBudgets>::new_borrow(slot))
        {
            Ok(both) => both,
            Err(_) => &mut data.memory_limiter,
        }
    });
    Ok(MemoryRefusal(refused))
}
