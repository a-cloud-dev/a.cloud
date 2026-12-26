use std::time::Duration;

use acloud_base::Result;
use acloud_base::secret::unix_now;
use sqlx::{FromRow, PgConnection};

use crate::index::has_vectors;
use crate::text::digest;
use crate::{DIMENSIONS, EmbedKind, Embedder, Kind, Search, embeddings};

const QUERY_BUDGET: Duration = Duration::from_millis(100);
const BATCH: usize = 16;
const PENDING: &str = "SELECT c.id, c.body, d.title, d.path, c.locators FROM search_chunk c
    JOIN search_doc d ON d.id = c.doc_id
    WHERE c.kind = ANY($1) AND NOT EXISTS (SELECT 1 FROM search_chunk_vec v WHERE v.chunk_id = c.id AND v.model = $3)
    ORDER BY c.id LIMIT $2";
const KEPT: &str =
    "SELECT hash, vec FROM search_embedding_cache WHERE model = $1 AND hash = ANY($2)";
const KEEP: &str = "INSERT INTO search_embedding_cache (model, hash, dims, vec, created_at)
    VALUES ($1, $2, $3, $4, $5) ON CONFLICT (model, hash) DO NOTHING";
const STORE: &str = "INSERT INTO search_chunk_vec (chunk_id, model, locators, emb)
    VALUES ($1, $2, $3, $4::text::halfvec)
    ON CONFLICT (chunk_id) DO UPDATE SET model = EXCLUDED.model, emb = EXCLUDED.emb";

type Vector = Vec<f32>;

#[derive(FromRow)]
struct Pending {
    id: i64,
    body: String,
    title: String,
    path: String,
    locators: Vec<i64>,
}

fn encode(vector: &[f32]) -> Vec<u8> {
    vector
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn decode(bytes: &[u8]) -> Vector {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|part| f32::from_le_bytes(*part))
        .collect()
}

pub fn literal(vector: &[f32]) -> String {
    let parts: Vec<String> = vector.iter().map(|value| format!("{value:.6}")).collect();
    format!("[{}]", parts.join(","))
}

impl Search {
    pub(crate) async fn vector_of(&self, model: &str, words: &str) -> Option<Vector> {
        let embedder = self.embedder.get()?;
        let texts = [words.to_owned()];
        let asked = embedder.embed(model, EmbedKind::Query, &texts);
        let answer = tokio::time::timeout(QUERY_BUDGET, asked).await.ok()?.ok()?;
        answer.into_iter().next().filter(|v| v.len() == DIMENSIONS)
    }

    pub(crate) async fn embed_pending(&self, limit: i64) -> Result<usize> {
        let Some(embedder) = self.embedder.get() else {
            return Ok(0);
        };
        let (model, rows) = self.pending(limit).await?;
        let mut done = 0;
        for batch in rows.chunks(BATCH) {
            done += self.embed_batch(embedder.as_ref(), &model, batch).await?;
        }
        Ok(done)
    }

    async fn pending(&self, limit: i64) -> Result<(String, Vec<Pending>)> {
        let mut c = self.db.connection().await?;
        let settings = embeddings(&mut c).await?;
        if !settings.enabled || !has_vectors(&mut c).await? {
            return Ok((settings.model, Vec::new()));
        }
        let kinds: Vec<i16> = Kind::ALL
            .into_iter()
            .filter(|kind| settings.allows(*kind))
            .map(Kind::code)
            .collect();
        let rows = sqlx::query_as(PENDING)
            .bind(&kinds)
            .bind(limit)
            .bind(&settings.model)
            .fetch_all(&mut *c)
            .await?;
        Ok((settings.model, rows))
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
        let mut vectors = kept(&mut *self.db.connection().await?, model, &hashes).await?;
        let missing: Vec<usize> = (0..batch.len())
            .filter(|index| vectors[*index].is_none())
            .collect();
        let inputs: Vec<String> = missing.iter().map(|index| texts[*index].clone()).collect();
        let fresh = if inputs.is_empty() {
            Vec::new()
        } else {
            embedder.embed(model, EmbedKind::Passage, &inputs).await?
        };
        let mut c = self.db.connection().await?;
        for (index, vector) in missing.into_iter().zip(fresh) {
            keep(&mut c, model, &hashes[index], &vector).await?;
            vectors[index] = Some(vector);
        }
        let mut stored = 0;
        for (row, vector) in batch.iter().zip(vectors) {
            if let Some(vector) = vector.filter(|v| v.len() == DIMENSIONS) {
                store(&mut c, row, model, &vector).await?;
                stored += 1;
            }
        }
        Ok(stored)
    }
}

async fn kept(c: &mut PgConnection, model: &str, hashes: &[String]) -> Result<Vec<Option<Vector>>> {
    let rows: Vec<(String, Vec<u8>)> = sqlx::query_as(KEPT)
        .bind(model)
        .bind(hashes)
        .fetch_all(c)
        .await?;
    let vector = |hash: &String| {
        let row = rows.iter().find(|(found, _)| found == hash)?;
        Some(decode(&row.1))
    };
    Ok(hashes.iter().map(vector).collect())
}

async fn keep(c: &mut PgConnection, model: &str, hash: &str, vector: &[f32]) -> Result<()> {
    sqlx::query(KEEP)
        .bind(model)
        .bind(hash)
        .bind(i32::try_from(vector.len()).unwrap_or(0))
        .bind(encode(vector))
        .bind(unix_now())
        .execute(c)
        .await?;
    Ok(())
}

async fn store(c: &mut PgConnection, row: &Pending, model: &str, vector: &[f32]) -> Result<()> {
    sqlx::query(STORE)
        .bind(row.id)
        .bind(model)
        .bind(&row.locators)
        .bind(literal(vector))
        .execute(c)
        .await?;
    Ok(())
}
