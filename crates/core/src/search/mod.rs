mod answer;
pub mod backfill;
pub mod embed;
pub mod extract;
mod fuse;
mod grants;
mod index_chat;
mod index_dav;
mod index_files;
mod index_issues;
mod index_mail;
mod index_wiki;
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

use std::sync::{Arc, OnceLock};

use sqlx::PgPool;

use crate::files::Files;
use crate::identity::Audit;
use crate::settings::Settings;

pub use embed::{DIMENSIONS, EmbedKind, Embedder, EmbeddingChange, EmbeddingSettings};
pub use extract::Extractor;
pub use kind::{Kind, MAILBOX_JOB, PROJECT_JOB, ROOM_JOB, WIKI_SPACE_JOB};
pub use model::{Answer, Facets, Group, Hit, Mode, Request, Snippet};
pub use outbox::{Backlog, Lane, Op, touch};
pub use rerank::Reranker;
pub use targets::Target;
pub use worker::WorkReport;

#[derive(Clone)]
pub struct Search {
    pub(crate) db: PgPool,
    files: Files,
    settings: Settings,
    audit: Audit,
    extractor: Arc<OnceLock<Arc<dyn Extractor>>>,
    embedder: Arc<OnceLock<Arc<dyn Embedder>>>,
    reranker: Arc<OnceLock<Arc<dyn Reranker>>>,
}

impl Search {
    pub(crate) fn new(db: PgPool, files: Files, settings: Settings, audit: Audit) -> Self {
        Self {
            db,
            files,
            settings,
            audit,
            extractor: Arc::new(OnceLock::new()),
            embedder: Arc::new(OnceLock::new()),
            reranker: Arc::new(OnceLock::new()),
        }
    }
}
