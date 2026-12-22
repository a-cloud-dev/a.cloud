use std::future::Future;

use crate::Result;

pub(crate) const BATCH: i64 = 1000;
const MAX_BATCHES: usize = 100;

pub(crate) async fn drain<F, Fut>(mut batch: F) -> Result<u64>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<u64>>,
{
    let mut total = 0;
    for _ in 0..MAX_BATCHES {
        let removed = batch().await?;
        total += removed;
        if removed < BATCH.unsigned_abs() {
            break;
        }
    }
    Ok(total)
}
