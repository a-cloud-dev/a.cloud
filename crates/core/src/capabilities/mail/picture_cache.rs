use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::OnceCell;

const KEPT_FOR: Duration = Duration::from_secs(120);
const MAX_MESSAGES: usize = 64;
const MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Default)]
pub(super) struct Extracted {
    pub remote: Vec<String>,
    pub inline: HashMap<usize, Vec<u8>>,
}

impl Extracted {
    fn size(&self) -> usize {
        let remote: usize = self.remote.iter().map(String::len).sum();
        remote + self.inline.values().map(Vec::len).sum::<usize>()
    }
}

struct Kept {
    since: Instant,
    cell: Arc<OnceCell<Extracted>>,
}

impl Kept {
    fn size(&self) -> usize {
        self.cell.get().map_or(0, Extracted::size)
    }
}

static KEPT: LazyLock<Mutex<HashMap<String, Kept>>> = LazyLock::new(Mutex::default);

pub(super) fn slot(content: &str) -> Arc<OnceCell<Extracted>> {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.retain(|_, entry| entry.since.elapsed() < KEPT_FOR);
    while kept.len() >= MAX_MESSAGES || kept.values().map(Kept::size).sum::<usize>() > MAX_BYTES {
        let oldest = kept.iter().min_by_key(|(_, entry)| entry.since);
        let Some(oldest) = oldest.map(|(content, _)| content.clone()) else {
            break;
        };
        kept.remove(&oldest);
    }
    let entry = kept.entry(content.to_owned()).or_insert_with(|| Kept {
        since: Instant::now(),
        cell: Arc::default(),
    });
    entry.cell.clone()
}
