use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use bytes::Bytes;
use tokio::{sync::OnceCell, time::Instant};

use crate::{
    error::{Error, Result},
    load::Loader,
    shape::incompatible,
    types::Digest,
};

pub(crate) use crate::load::{Loaded, Probe};

type Cell = Arc<OnceCell<Arc<Loaded>>>;

struct Slot {
    claims: usize,
    cell: Cell,
}

pub(crate) struct Pool {
    loader: Arc<Loader>,
    slots: Mutex<HashMap<Digest, Slot>>,
    sequence: AtomicU64,
    compilations: Arc<AtomicU64>,
}

struct Claim {
    pool: Arc<Pool>,
    digest: Digest,
    cell: Cell,
}

pub(crate) struct Lease {
    claim: Claim,
    pub(crate) loaded: Arc<Loaded>,
}

impl Pool {
    pub(crate) fn new(loader: Loader) -> Arc<Self> {
        Arc::new(Self {
            loader: Arc::new(loader),
            slots: Mutex::default(),
            sequence: AtomicU64::new(0),
            compilations: Arc::default(),
        })
    }

    pub(crate) fn loaded(&self) -> usize {
        self.slots()
            .values()
            .filter(|slot| slot.cell.initialized())
            .count()
    }

    pub(crate) fn compilations(&self) -> u64 {
        self.compilations.load(Ordering::Relaxed)
    }

    pub(crate) fn probe(&self, digest: &Digest) -> Option<Probe> {
        self.slots().get(digest)?.cell.get()?.probe()
    }

    pub(crate) async fn acquire(
        self: &Arc<Self>,
        digest: &Digest,
        bytes: Bytes,
        until: Option<Instant>,
    ) -> Result<Lease> {
        let claim = self.claim(digest);
        let content = blake3::hash(&bytes);
        let loaded = claim
            .cell
            .get_or_try_init(|| self.compile(digest, bytes, until))
            .await?
            .clone();
        if loaded.content != content {
            return Err(incompatible(format!(
                "digest {digest} already names different component bytes"
            )));
        }
        Ok(Lease { claim, loaded })
    }

    async fn compile(
        &self,
        digest: &Digest,
        bytes: Bytes,
        until: Option<Instant>,
    ) -> Result<Arc<Loaded>> {
        let sequence = self.sequence.fetch_add(1, Ordering::Relaxed);
        let workload_id = format!("{digest}.{sequence}");
        let loader = self.loader.clone();
        let compilations = self.compilations.clone();
        tokio::spawn(async move {
            compilations.fetch_add(1, Ordering::Relaxed);
            loader.load(workload_id, bytes, until).await.map(Arc::new)
        })
        .await
        .map_err(|error| Error::Unavailable(format!("component load failed: {error}")))?
    }

    fn claim(self: &Arc<Self>, digest: &Digest) -> Claim {
        let mut slots = self.slots();
        let slot = slots.entry(digest.clone()).or_insert_with(|| Slot {
            claims: 0,
            cell: Cell::default(),
        });
        slot.claims += 1;
        Claim {
            pool: self.clone(),
            digest: digest.clone(),
            cell: slot.cell.clone(),
        }
    }

    fn slots(&self) -> MutexGuard<'_, HashMap<Digest, Slot>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut slots = self.pool.slots();
        if let Some(slot) = slots.get_mut(&self.digest) {
            slot.claims -= 1;
            if slot.claims == 0 {
                slots.remove(&self.digest);
            }
        }
    }
}

impl Lease {
    pub(crate) fn digest(&self) -> &Digest {
        &self.claim.digest
    }

    pub(crate) async fn release(self) {
        let Self { claim, loaded } = self;
        let cell = claim.cell.clone();
        drop(claim);
        drop(loaded);
        if let Some(loaded) = Arc::into_inner(cell)
            .and_then(OnceCell::into_inner)
            .and_then(Arc::into_inner)
        {
            loaded.unload().await;
        }
    }
}
