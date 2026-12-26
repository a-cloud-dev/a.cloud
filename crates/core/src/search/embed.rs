use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use sqlx::FromRow;

use super::store::vectors_present;
use super::text::digest;
use super::{Kind, Search};
use crate::identity::{NewAuditEvent, Outcome};
use crate::secret::unix_now;
use crate::{Error, Result};

pub const DIMENSIONS: usize = 384;
pub const QUERY_BUDGET: Duration = Duration::from_millis(100);
const BATCH: usize = 16;
const KEY_ENABLED: &str = "search.embeddings.enabled";
const KEY_REMOTE: &str = "search.embeddings.remote";
const KEY_ENDPOINT: &str = "search.embeddings.endpoint";
pub const DEFAULT_MODEL: &str = "granite-embedding-97m-multilingual-r2";
const KEY_MODEL: &str = "search.embeddings.model";
const KEY_RERANK: &str = "search.rerank.enabled";
const KEY_KINDS: &str = "search.embeddings.kinds";
const KEY_CONFIRMED: &str = "search.embeddings.confirmed";
const KEYS: [&str; 7] = [
    KEY_ENABLED,
    KEY_REMOTE,
    KEY_ENDPOINT,
    KEY_MODEL,
    KEY_RERANK,
    KEY_KINDS,
    KEY_CONFIRMED,
];
const PRIVATE_KINDS: [Kind; 1] = [Kind::Plugin];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmbedKind {
    Query,
    Passage,
}

pub type Embedding<'a> = Pin<Box<dyn Future<Output = Result<Vec<Vec<f32>>>> + Send + 'a>>;

pub trait Embedder: Send + Sync {
    fn embed<'a>(&'a self, model: &'a str, kind: EmbedKind, texts: &'a [String]) -> Embedding<'a>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddingSettings {
    pub enabled: bool,
    pub remote: bool,
    pub endpoint: String,
    pub model: String,
    pub rerank: bool,
    pub confirmed_by: Option<i64>,
    pub kinds: Vec<Kind>,
}

#[derive(Clone, Debug, Default)]
pub struct EmbeddingChange {
    pub enabled: bool,
    pub remote: bool,
    pub endpoint: String,
    pub model: String,
    pub rerank: bool,
    pub confirm_remote: bool,
    pub kinds: Option<Vec<Kind>>,
}

impl EmbeddingSettings {
    pub fn allows_rerank(&self, kind: Kind) -> bool {
        self.rerank && kind.is_indexed() && (!self.remote || self.kinds.contains(&kind))
    }

    pub fn allows(&self, kind: Kind) -> bool {
        self.enabled && kind.is_indexed() && (!self.remote || self.kinds.contains(&kind))
    }
}

fn default_kinds() -> Vec<Kind> {
    Kind::ALL
        .into_iter()
        .filter(|kind| kind.is_indexed() && !PRIVATE_KINDS.contains(kind))
        .collect()
}

fn parse_kinds(text: &str) -> Vec<Kind> {
    text.split(',').filter_map(Kind::parse).collect()
}

fn encode(vector: &[f32]) -> Vec<u8> {
    vector
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn decode(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|part| f32::from_le_bytes(*part))
        .collect()
}

pub(super) fn literal(vector: &[f32]) -> String {
    let parts: Vec<String> = vector.iter().map(|value| format!("{value:.6}")).collect();
    format!("[{}]", parts.join(","))
}

#[derive(FromRow)]
struct Pending {
    id: i64,
    body: String,
    title: String,
    path: String,
    locators: Vec<i64>,
}

impl Search {
    pub fn set_embedder(&self, embedder: Arc<dyn Embedder>) {
        let _ = self.embedder.set(embedder);
    }

    pub async fn embedding_settings(&self) -> Result<EmbeddingSettings> {
        let stored = self.settings.get_all(&KEYS).await?;
        let get = |key: &str| stored.get(key).map(String::as_str);
        let confirmed = get(KEY_CONFIRMED).unwrap_or_default();
        let kinds = get(KEY_KINDS).map_or_else(default_kinds, parse_kinds);
        Ok(EmbeddingSettings {
            enabled: get(KEY_ENABLED) == Some("1"),
            remote: get(KEY_REMOTE) == Some("1"),
            endpoint: get(KEY_ENDPOINT).unwrap_or_default().to_owned(),
            model: get(KEY_MODEL)
                .filter(|model| !model.is_empty())
                .unwrap_or(DEFAULT_MODEL)
                .to_owned(),
            rerank: get(KEY_RERANK) == Some("1"),
            confirmed_by: confirmed.split(':').next().and_then(|id| id.parse().ok()),
            kinds,
        })
    }

    pub async fn configure_embeddings(
        &self,
        admin: i64,
        change: &EmbeddingChange,
    ) -> Result<EmbeddingSettings> {
        if change.enabled && change.remote {
            if change.endpoint.trim().is_empty() {
                return Err(Error::invalid("endpoint", "an endpoint is required"));
            }
            if !change.confirm_remote {
                return Err(Error::invalid(
                    "confirm",
                    "sending the text of indexed content to an external endpoint must be confirmed",
                ));
            }
        }
        let kinds = change.kinds.clone().unwrap_or_else(default_kinds);
        let names: Vec<&str> = kinds.iter().map(|kind| kind.name()).collect();
        let flag = |on: bool| if on { "1" } else { "0" };
        let writes = [
            (KEY_ENABLED, flag(change.enabled).to_owned()),
            (KEY_REMOTE, flag(change.remote).to_owned()),
            (KEY_ENDPOINT, change.endpoint.trim().to_owned()),
            (KEY_MODEL, change.model.trim().to_owned()),
            (KEY_RERANK, flag(change.rerank).to_owned()),
            (KEY_KINDS, names.join(",")),
        ];
        for (key, value) in writes {
            self.put_setting(key, &value).await?;
        }
        if change.enabled && change.remote {
            self.put_setting(KEY_CONFIRMED, &format!("{admin}:{}", unix_now()))
                .await?;
        }
        self.audit_embeddings(admin, change, &names).await?;
        self.embedding_settings().await
    }

    async fn put_setting(&self, key: &str, value: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ($1, $2)
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(key)
        .bind(value)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn audit_embeddings(
        &self,
        admin: i64,
        change: &EmbeddingChange,
        kinds: &[&str],
    ) -> Result<()> {
        let mut details = std::collections::BTreeMap::new();
        details.insert("enabled".to_owned(), change.enabled.to_string());
        details.insert("remote".to_owned(), change.remote.to_string());
        details.insert("endpoint".to_owned(), change.endpoint.trim().to_owned());
        details.insert("model".to_owned(), change.model.trim().to_owned());
        details.insert("rerank".to_owned(), change.rerank.to_string());
        details.insert("kinds".to_owned(), kinds.join(","));
        self.audit
            .record(NewAuditEvent {
                actor_id: Some(admin),
                actor_name: String::new(),
                action: "search.embeddings.configure".to_owned(),
                outcome: Outcome::Ok,
                object_type: "search".to_owned(),
                object_id: "embeddings".to_owned(),
                object_label: String::new(),
                ip: String::new(),
                user_agent: String::new(),
                details,
            })
            .await?;
        Ok(())
    }

    pub async fn vectors_ready(&self) -> Result<bool> {
        let mut connection = self.db.acquire().await?;
        vectors_present(&mut connection).await
    }

    pub fn has_embedder(&self) -> bool {
        self.embedder.get().is_some()
    }

    pub async fn embed_query(&self, text: &str) -> Option<Vec<f32>> {
        let embedder = self.embedder.get()?;
        let settings = self.embedding_settings().await.ok()?;
        if !settings.enabled {
            return None;
        }
        let texts = [text.to_owned()];
        let answer = tokio::time::timeout(
            QUERY_BUDGET,
            embedder.embed(&settings.model, EmbedKind::Query, &texts),
        )
        .await
        .ok()?
        .ok()?;
        answer.into_iter().next().filter(|v| v.len() == DIMENSIONS)
    }

    pub async fn embed_pending(&self, limit: i64) -> Result<usize> {
        let Some(embedder) = self.embedder.get() else {
            return Ok(0);
        };
        let settings = self.embedding_settings().await?;
        let mut connection = self.db.acquire().await?;
        if !settings.enabled || !vectors_present(&mut connection).await? {
            return Ok(0);
        }
        drop(connection);
        let kinds: Vec<i16> = Kind::ALL
            .into_iter()
            .filter(|kind| settings.allows(*kind))
            .map(Kind::code)
            .collect();
        let rows: Vec<Pending> = sqlx::query_as(
            "SELECT c.id, c.body, d.title, d.path, c.locators FROM search_chunk c
             JOIN search_doc d ON d.id = c.doc_id
             WHERE c.kind = ANY($1) AND NOT EXISTS (SELECT 1 FROM search_chunk_vec v WHERE v.chunk_id = c.id AND v.model = $3)
             ORDER BY c.id LIMIT $2",
        )
        .bind(&kinds)
        .bind(limit)
        .bind(&settings.model)
        .fetch_all(&self.db)
        .await?;
        let mut done = 0;
        for batch in rows.chunks(BATCH) {
            done += self
                .embed_batch(embedder.as_ref(), &settings.model, batch)
                .await?;
        }
        Ok(done)
    }

    async fn embed_batch(
        &self,
        embedder: &dyn Embedder,
        model: &str,
        batch: &[Pending],
    ) -> Result<usize> {
        let texts: Vec<String> = batch
            .iter()
            .map(|row| format!("Titel: {} / Pfad: {}\n{}", row.title, row.path, row.body))
            .collect();
        let hashes: Vec<String> = texts.iter().map(|text| digest(text)).collect();
        let mut vectors = self.cached_vectors(model, &hashes).await?;
        let missing: Vec<usize> = (0..batch.len())
            .filter(|index| vectors[*index].is_none())
            .collect();
        if !missing.is_empty() {
            let inputs: Vec<String> = missing.iter().map(|index| texts[*index].clone()).collect();
            let fresh = embedder.embed(model, EmbedKind::Passage, &inputs).await?;
            for (index, vector) in missing.into_iter().zip(fresh) {
                self.cache_vector(model, &hashes[index], &vector).await?;
                vectors[index] = Some(vector);
            }
        }
        let mut stored = 0;
        for (row, vector) in batch.iter().zip(vectors) {
            if let Some(vector) = vector.filter(|v| v.len() == DIMENSIONS) {
                self.store_vector(row, model, &vector).await?;
                stored += 1;
            }
        }
        Ok(stored)
    }

    async fn cached_vectors(
        &self,
        model: &str,
        hashes: &[String],
    ) -> Result<Vec<Option<Vec<f32>>>> {
        let rows: Vec<(String, Vec<u8>)> = sqlx::query_as(
            "SELECT hash, vec FROM search_embedding_cache WHERE model = $1 AND hash = ANY($2)",
        )
        .bind(model)
        .bind(hashes)
        .fetch_all(&self.db)
        .await?;
        Ok(hashes
            .iter()
            .map(|hash| {
                rows.iter()
                    .find(|(found, _)| found == hash)
                    .map(|(_, bytes)| decode(bytes))
            })
            .collect())
    }

    async fn cache_vector(&self, model: &str, hash: &str, vector: &[f32]) -> Result<()> {
        sqlx::query(
            "INSERT INTO search_embedding_cache (model, hash, dims, vec, created_at)
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT (model, hash) DO NOTHING",
        )
        .bind(model)
        .bind(hash)
        .bind(i32::try_from(vector.len()).unwrap_or(0))
        .bind(encode(vector))
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn store_vector(&self, row: &Pending, model: &str, vector: &[f32]) -> Result<()> {
        sqlx::query(
            "INSERT INTO search_chunk_vec (chunk_id, model, locators, emb)
             VALUES ($1, $2, $3, $4::text::halfvec)
             ON CONFLICT (chunk_id) DO UPDATE SET model = EXCLUDED.model, emb = EXCLUDED.emb",
        )
        .bind(row.id)
        .bind(model)
        .bind(&row.locators)
        .bind(literal(vector))
        .execute(&self.db)
        .await?;
        Ok(())
    }
}
