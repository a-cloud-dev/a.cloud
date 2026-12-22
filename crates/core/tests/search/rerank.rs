use std::sync::Arc;

use acloud_core::search::rerank::Reranking;
use acloud_core::search::{EmbeddingChange, Reranker};
use sqlx::PgPool;

use crate::kit::*;

struct Prefers(&'static str);

impl Reranker for Prefers {
    fn rerank<'a>(
        &'a self,
        _model: &'a str,
        _query: &'a str,
        documents: &'a [String],
    ) -> Reranking<'a> {
        Box::pin(async move {
            Ok(documents
                .iter()
                .map(|doc| if doc.contains(self.0) { 1.0 } else { 0.0 })
                .collect())
        })
    }
}

async fn corpus(db: PgPool) -> (World, i64) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    page(&w, alice, "Bericht Alpha", "bericht quartal alpha routine").await;
    page(&w, alice, "Bericht Beta", "bericht quartal beta wichtig").await;
    index(&w).await;
    (w, alice)
}

async fn switch(w: &World, admin: i64, rerank: bool) {
    w.cloud
        .search
        .configure_embeddings(
            admin,
            &EmbeddingChange {
                rerank,
                ..EmbeddingChange::default()
            },
        )
        .await
        .unwrap();
}

#[sqlx::test]
async fn the_reranker_reorders_the_top_hits_only_when_the_administrator_switched_it_on(db: PgPool) {
    let (w, alice) = corpus(db).await;
    w.cloud.search.set_reranker(Arc::new(Prefers("wichtig")));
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
    w.cloud.search.set_reranker(Arc::new(Prefers("wichtig")));
    switch(&w, alice, true).await;
    assert!(hits(&find(&w, eve, "bericht quartal").await).is_empty());
    assert!(!instant(&w, alice, "bericht").await.reranked);
}
