mod letter;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::Semaphore;

use self::letter::{Look, png};

const CONCURRENT_RENDERS: usize = 2;

pub struct Avatars {
    cache: Mutex<HashMap<Look, Arc<Vec<u8>>>>,
    permits: Semaphore,
}

impl Avatars {
    pub fn new() -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
            permits: Semaphore::new(CONCURRENT_RENDERS),
        }
    }

    pub async fn get(&self, name: &str, size: u32) -> Option<Arc<Vec<u8>>> {
        let look = Look::of(name, size);
        if let Some(found) = self.cached(&look) {
            return Some(found);
        }
        let _turn = self.permits.acquire().await.ok()?;
        let rendered = Arc::new(tokio::task::spawn_blocking(move || png(look)).await.ok()?);
        self.cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(look, Arc::clone(&rendered));

        Some(rendered)
    }

    fn cached(&self, look: &Look) -> Option<Arc<Vec<u8>>> {
        self.cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(look)
            .cloned()
    }
}

impl Default for Avatars {
    fn default() -> Self {
        Self::new()
    }
}
