use std::time::Duration;

use crate::{Hit, Search, embeddings};

const TOP: usize = 30;
const BUDGET: Duration = Duration::from_millis(1500);
const MODEL: &str = "reranker";

fn document(hit: &Hit) -> String {
    let body = hit
        .snippet
        .as_ref()
        .map_or("", |snippet| snippet.text.as_str());
    format!("{}\n{}\n{}", hit.title, hit.path, body)
}

impl Search {
    pub(crate) async fn rerank(&self, words: &str, hits: &[Hit]) -> Option<Vec<Hit>> {
        let reranker = self.reranker.get()?;
        let settings = embeddings(&mut *self.db.connection().await.ok()?)
            .await
            .ok()?;
        if !settings.rerank || words.trim().is_empty() {
            return None;
        }
        let slots: Vec<usize> = (0..hits.len())
            .filter(|slot| settings.allows_rerank(hits[*slot].kind))
            .take(TOP)
            .collect();
        if slots.len() < 2 {
            return None;
        }
        let documents: Vec<String> = slots.iter().map(|slot| document(&hits[*slot])).collect();
        let asked = reranker.rerank(MODEL, words, &documents);
        let scores = tokio::time::timeout(BUDGET, asked).await.ok()?.ok()?;
        if scores.len() != slots.len() {
            return None;
        }
        let mut order: Vec<usize> = (0..slots.len()).collect();
        order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
        let mut ranked = hits.to_vec();
        for (slot, index) in slots.iter().zip(order) {
            ranked[*slot] = hits[slots[index]].clone();
        }
        Some(ranked)
    }
}
