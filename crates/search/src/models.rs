use acloud_base::Result;
use async_trait::async_trait;

pub const DIMENSIONS: usize = 384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmbedKind {
    Query,
    Passage,
}

#[async_trait]
pub trait Embedder: Send + Sync {
    async fn embed(&self, model: &str, kind: EmbedKind, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}

#[async_trait]
pub trait Reranker: Send + Sync {
    async fn rerank(&self, model: &str, query: &str, documents: &[String]) -> Result<Vec<f32>>;
}
