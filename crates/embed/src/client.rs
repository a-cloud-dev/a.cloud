use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use ureq::http::Uri;

use acloud_base::{Error, Result};
use acloud_search::{EmbedKind, Embedder, EmbeddingSettings, Reranker};
use async_trait::async_trait;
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

    fn key(&self, settings: &EmbeddingSettings) -> Option<String> {
        let is_of_the_local_service = self.local_url.is_some();
        self.api_key
            .clone()
            .filter(|_| !(settings.remote && is_of_the_local_service))
    }

    fn base(&self, settings: &EmbeddingSettings) -> Result<String> {
        let base = if settings.remote {
            settings.endpoint.trim().to_owned()
        } else {
            self.local_url.clone().unwrap_or_default()
        };
        let address = Address::of(&base)?;
        if settings.remote && !address.is_encrypted && !address.is_this_machine {
            return Err(Error::invalid("endpoint", "an https endpoint is required"));
        }
        Ok(base.trim_end_matches('/').to_owned())
    }

    fn base_url(&self, settings: &EmbeddingSettings) -> Result<String> {
        Ok(format!("{}/embeddings", self.base(settings)?))
    }
}

struct Address {
    is_encrypted: bool,
    is_this_machine: bool,
}

impl Address {
    fn of(url: &str) -> Result<Self> {
        let refused = || Error::invalid("endpoint", "an http or https endpoint is required");
        let parsed: Uri = url.parse().map_err(|_| refused())?;
        let authority = parsed.authority().ok_or_else(refused)?;
        if authority.as_str().contains('@') {
            return Err(Error::invalid(
                "endpoint",
                "an endpoint without a user name is required",
            ));
        }
        let is_encrypted = match parsed.scheme_str() {
            Some("https") => true,
            Some("http") => false,
            _ => return Err(refused()),
        };
        Ok(Self {
            is_encrypted,
            is_this_machine: ["127.0.0.1", "localhost", "[::1]"].contains(&authority.host()),
        })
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

#[async_trait]
impl Embedder for HttpEmbedder {
    async fn embed(&self, model: &str, _: EmbedKind, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let settings = (self.settings)().await?;
        let url = self.base_url(&settings)?;
        let key = self.key(&settings);
        let model = model.to_owned();
        let mut vectors = Vec::with_capacity(texts.len());
        for batch in texts.chunks(MAX_INPUTS) {
            let (url, key, model, batch) =
                (url.clone(), key.clone(), model.clone(), batch.to_vec());
            let found =
                tokio::task::spawn_blocking(move || request(&url, key.as_deref(), &model, &batch))
                    .await
                    .map_err(|_| Error::WorkerStopped)??;
            vectors.extend(found);
        }
        Ok(vectors)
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

#[async_trait]
impl Reranker for HttpEmbedder {
    async fn rerank(&self, model: &str, query: &str, documents: &[String]) -> Result<Vec<f32>> {
        let settings = (self.settings)().await?;
        let url = format!("{}/rerank", self.base(&settings)?);
        let (key, model, query, documents) = (
            self.key(&settings),
            model.to_owned(),
            query.to_owned(),
            documents.to_vec(),
        );
        tokio::task::spawn_blocking(move || {
            ranking(&url, key.as_deref(), &model, &query, &documents)
        })
        .await
        .map_err(|_| Error::WorkerStopped)?
    }
}
