mod answer;
pub mod backfill;
pub mod embed;
pub mod extract;
mod fuse;
mod grants;
mod index_files;
mod kind;
mod lanes;
pub mod locator;
pub mod model;
pub mod operators;
pub mod outbox;
mod query;
pub mod rerank;
pub(crate) mod store;
mod targets;
pub mod text;
mod verify;
mod worker;

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use acloud_base::Db;
use acloud_files::blobs::Blobs;
use sqlx::PgPool;

use crate::iam::Iam;
use crate::identity::Audit;

pub use embed::{DIMENSIONS, EmbedKind, Embedder, EmbeddingChange, EmbeddingSettings};
pub use extract::Extractor;
pub use kind::Kind;
pub(crate) use lanes::prefix_query;
pub use model::{Answer, Facets, Group, Hit, Mode, Patience, Request, Snippet};
pub use outbox::{Backlog, Lane, Op, touch};
pub use rerank::Reranker;
pub use targets::Target;
pub use worker::WorkReport;

#[derive(Clone)]
pub struct Search {
    pub(crate) db: PgPool,
    base: Db,
    blobs: Blobs,
    iam: Iam,
    audit: Audit,
    extractor: Arc<OnceLock<Arc<dyn Extractor>>>,
    embedder: Arc<OnceLock<Arc<dyn Embedder>>>,
    reranker: Arc<OnceLock<Arc<dyn Reranker>>>,
    looked_at: Arc<Mutex<Option<Instant>>>,
}

impl Search {
    pub(crate) fn new(db: PgPool, base: Db, blobs: Blobs, iam: Iam, audit: Audit) -> Self {
        Self {
            db,
            base,
            blobs,
            iam,
            audit,
            extractor: Arc::new(OnceLock::new()),
            embedder: Arc::new(OnceLock::new()),
            reranker: Arc::new(OnceLock::new()),
            looked_at: Arc::default(),
        }
    }
}
