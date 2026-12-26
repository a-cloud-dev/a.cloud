use std::sync::Arc;

use acloud_base::Error;
use acloud_search::{EmbeddingChange, Reranker};
use async_trait::async_trait;
use sqlx::PgPool;

use crate::kit::*;

struct Prefers(&'static str);

#[async_trait]
impl Reranker for Prefers {
    async fn rerank(&self, _: &str, _: &str, documents: &[String]) -> Result<Vec<f32>, Error> {
        let score = |doc: &String| if doc.contains(self.0) { 1.0 } else { 0.0 };
        Ok(documents.iter().map(score).collect())
    }
}

async fn corpus(db: PgPool) -> (World, i64) {
    let w = world(db);
    let alice = admin(&w, "alice").await;
    page(&w, alice, "Bericht Alpha", "bericht quartal alpha routine").await;
    page(&w, alice, "Bericht Beta", "bericht quartal beta wichtig").await;
    index(&w).await;
    (w, alice)
}

async fn switch(w: &World, admin: i64, rerank: bool) {
    let change = EmbeddingChange {
        rerank,
        ..EmbeddingChange::default()
    };
    configure(w, admin, &change).await.unwrap();
}

#[sqlx::test]
async fn the_reranker_reorders_the_top_hits_only_when_the_administrator_switched_it_on(db: PgPool) {
    let (w, alice) = corpus(db).await;
    w.cloud.search.use_reranker(Arc::new(Prefers("wichtig")));
    let plain = find(&w, alice, "bericht quartal").await;
    assert!(!plain.reranked);
    switch(&w, alice, true).await;
    let reranked = find(&w, alice, "bericht quartal").await;
    assert!(reranked.reranked);
    assert_eq!(titles(&reranked)[0], "Bericht Beta");
    let mut left = titles(&plain);
    let mut right = titles(&reranked);
    left.sort();
    right.sort();
    assert_eq!(left, right);
    switch(&w, alice, false).await;
    assert!(!find(&w, alice, "bericht quartal").await.reranked);
}

#[sqlx::test]
async fn reranking_never_adds_or_reveals_anything_and_instant_mode_skips_it(db: PgPool) {
    let (w, alice) = corpus(db).await;
    let eve = user(&w, "eve").await;
    w.cloud.search.use_reranker(Arc::new(Prefers("wichtig")));
    switch(&w, alice, true).await;
    assert!(hits(&find(&w, eve, "bericht quartal").await).is_empty());
    assert!(!instant(&w, alice, "bericht").await.reranked);
}
