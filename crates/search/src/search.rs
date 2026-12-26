use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use acloud_base::{Db, Result};

use crate::{Embedder, Reranker, Sources, Trail, index};

#[derive(Clone)]
pub struct Search {
    pub(crate) db: Db,
    pub(crate) sources: Sources,
    pub(crate) trail: Arc<dyn Trail>,
    pub(crate) embedder: Arc<OnceLock<Arc<dyn Embedder>>>,
    pub(crate) reranker: Arc<OnceLock<Arc<dyn Reranker>>>,
    pub(crate) looked_at: Arc<Mutex<Option<Instant>>>,
}

impl Search {
    pub fn new(db: Db, sources: Sources, trail: Arc<dyn Trail>) -> Self {
        Self {
            db,
            sources,
            trail,
            embedder: Arc::default(),
            reranker: Arc::default(),
            looked_at: Arc::default(),
        }
    }

    pub fn use_embedder(&self, embedder: Arc<dyn Embedder>) {
        let _ = self.embedder.set(embedder);
    }

    pub fn use_reranker(&self, reranker: Arc<dyn Reranker>) {
        let _ = self.reranker.set(reranker);
    }

    pub const fn sources(&self) -> &Sources {
        &self.sources
    }

    pub fn has_embedder(&self) -> bool {
        self.embedder.get().is_some()
    }

    pub async fn has_vectors(&self) -> Result<bool> {
        index::has_vectors(&mut *self.db.connection().await?).await
    }
}
