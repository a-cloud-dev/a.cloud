use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use acloud_base::{Error, Result};
use acloud_core::search::embed::Embedding;
use acloud_core::search::rerank::Reranking;
use acloud_core::search::{EmbedKind, Embedder, EmbeddingSettings, Reranker};
use serde::Deserialize;
use serde_json::json;

use crate::DIMENSIONS;

const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_INPUTS: usize = 64;

pub type EndpointSource =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Result<EmbeddingSettings>> + Send>> + Send + Sync>;

pub struct HttpEmbedder {
    settings: EndpointSource,
    local_url: Option<String>,
    api_key: Option<String>,
}

#[derive(Deserialize)]
struct Answer {
    data: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    index: usize,
    embedding: Vec<f32>,
}

impl HttpEmbedder {
    pub fn new(
        settings: EndpointSource,
        local_url: Option<String>,
        api_key: Option<String>,
    ) -> Self {
        Self {
            settings,
            local_url,
            api_key,
        }
    }

    fn base(&self, settings: &EmbeddingSettings) -> Result<String> {
        let base = if settings.remote {
            settings.endpoint.trim().to_owned()
        } else {
            self.local_url.clone().unwrap_or_default()
        };
        if !(base.starts_with("http://") || base.starts_with("https://")) {
            return Err(Error::invalid(
                "endpoint",
                "an http or https endpoint is required",
            ));
        }
        Ok(base.trim_end_matches('/').to_owned())
    }

    fn base_url(&self, settings: &EmbeddingSettings) -> Result<String> {
        Ok(format!("{}/embeddings", self.base(settings)?))
    }
}

fn request(url: &str, key: Option<&str>, model: &str, texts: &[String]) -> Result<Vec<Vec<f32>>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let mut call = agent.post(url);
    if let Some(key) = key {
        call = call.header("Authorization", &format!("Bearer {key}"));
    }
    let body = json!({
        "model": model,
        "input": texts,
        "dimensions": DIMENSIONS,
        "encoding_format": "float",
    });
    let mut response = call
        .send_json(body)
        .map_err(|_| Error::invalid("endpoint", "the embedding endpoint did not answer"))?;
    let mut answer: Answer = response.body_mut().read_json().map_err(|_| {
        Error::invalid(
            "endpoint",
            "the embedding endpoint answered in an unknown format",
        )
    })?;
    answer.data.sort_by_key(|item| item.index);
    let vectors: Vec<Vec<f32>> = answer.data.into_iter().map(|item| item.embedding).collect();
    if vectors.len() != texts.len() || vectors.iter().any(|v| v.len() != DIMENSIONS) {
        return Err(Error::invalid(
            "endpoint",
            format!("the endpoint must answer {DIMENSIONS} dimensions for every text"),
        ));
    }
    Ok(vectors)
}

impl Embedder for HttpEmbedder {
    fn embed<'a>(&'a self, model: &'a str, _kind: EmbedKind, texts: &'a [String]) -> Embedding<'a> {
        Box::pin(async move {
            let settings = (self.settings)().await?;
            let url = self.base_url(&settings)?;
            let key = self.api_key.clone();
            let model = model.to_owned();
            let mut vectors = Vec::with_capacity(texts.len());
            for batch in texts.chunks(MAX_INPUTS) {
                let (url, key, model, batch) =
                    (url.clone(), key.clone(), model.clone(), batch.to_vec());
                let found = tokio::task::spawn_blocking(move || {
                    request(&url, key.as_deref(), &model, &batch)
                })
                .await
                .map_err(|_| Error::WorkerStopped)??;
                vectors.extend(found);
            }
            Ok(vectors)
        })
    }
}

#[derive(Deserialize)]
struct Ranked {
    results: Vec<Score>,
}

#[derive(Deserialize)]
struct Score {
    index: usize,
    relevance_score: f32,
}

fn ranking(
    url: &str,
    key: Option<&str>,
    model: &str,
    query: &str,
    documents: &[String],
) -> Result<Vec<f32>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let mut call = agent.post(url);
    if let Some(key) = key {
        call = call.header("Authorization", &format!("Bearer {key}"));
    }
    let mut response = call
        .send_json(json!({"model": model, "query": query, "documents": documents}))
        .map_err(|_| Error::invalid("endpoint", "the rerank endpoint did not answer"))?;
    let answer: Ranked = response.body_mut().read_json().map_err(|_| {
        Error::invalid(
            "endpoint",
            "the rerank endpoint answered in an unknown format",
        )
    })?;
    let mut scores = vec![f32::MIN; documents.len()];
    for result in answer.results {
        if let Some(slot) = scores.get_mut(result.index) {
            *slot = result.relevance_score;
        }
    }
    Ok(scores)
}

impl Reranker for HttpEmbedder {
    fn rerank<'a>(
        &'a self,
        model: &'a str,
        query: &'a str,
        documents: &'a [String],
    ) -> Reranking<'a> {
        Box::pin(async move {
            let settings = (self.settings)().await?;
            let url = format!("{}/rerank", self.base(&settings)?);
            let (key, model, query, documents) = (
                self.api_key.clone(),
                model.to_owned(),
                query.to_owned(),
                documents.to_vec(),
            );
            tokio::task::spawn_blocking(move || {
                ranking(&url, key.as_deref(), &model, &query, &documents)
            })
            .await
            .map_err(|_| Error::WorkerStopped)?
        })
    }
}
