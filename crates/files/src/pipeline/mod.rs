mod read;
mod share;
mod write;

use std::sync::{Arc, LazyLock};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use acloud_base::{Error, Result};

pub(crate) use read::read_range;
pub use share::{ReadShare, ReadShares};
pub(crate) use write::{write_file, write_into};

const CHUNK_BYTES: usize = 512 * 1024;
const UNIT_BYTES: usize = 64 * 1024;
const BUDGET_UNITS: u32 = 2048;

static BUDGET: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(BUDGET_UNITS as usize)));
static WRITE_BUDGET: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(BUDGET_UNITS as usize / 2)));

fn units(bytes: usize) -> u32 {
    u32::try_from(bytes.div_ceil(UNIT_BYTES))
        .unwrap_or(BUDGET_UNITS)
        .clamp(1, BUDGET_UNITS)
}

async fn reserve_write(bytes: usize) -> Result<OwnedSemaphorePermit> {
    Arc::clone(&WRITE_BUDGET)
        .acquire_many_owned(units(bytes).min(BUDGET_UNITS / 2))
        .await
        .map_err(|_| Error::WorkerStopped)
}
