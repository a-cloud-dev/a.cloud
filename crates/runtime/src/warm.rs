use std::sync::{Mutex, MutexGuard, PoisonError};

use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{Store, component::Instance};

use crate::{
    memory::MemoryRefusal,
    types::{Digest, PluginId},
};

pub(crate) struct Guest {
    pub(crate) store: Store<SharedCtx>,
    pub(crate) instance: Option<Instance>,
    pub(crate) memory: MemoryRefusal,
}

struct Parked {
    path: Vec<PluginId>,
    digest: Digest,
    guest: Guest,
}

#[derive(Default)]
pub(crate) struct Warm(Mutex<Vec<Parked>>);

impl Warm {
    pub(crate) fn take(&self, path: &[PluginId], digest: &Digest) -> Option<Guest> {
        let mut parked = self.parked();
        let at = parked
            .iter()
            .position(|found| found.path == path && &found.digest == digest)?;
        Some(parked.swap_remove(at).guest)
    }

    pub(crate) fn make_room(&self, running: usize, max_stores: usize) {
        let mut parked = self.parked();
        parked.truncate(max_stores.saturating_sub(running));
    }

    pub(crate) fn park(&self, path: Vec<PluginId>, digest: Digest, guest: Guest) {
        self.parked().push(Parked {
            path,
            digest,
            guest,
        });
    }

    fn parked(&self) -> MutexGuard<'_, Vec<Parked>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
