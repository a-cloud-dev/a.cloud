use std::time::Duration;

use acloud_base::Result;
use sqlx::postgres::PgArguments;
use sqlx::query::QueryAs;
use sqlx::{FromRow, Postgres};

use crate::fuse::{Fused, TITLE_WEIGHT, VECTOR_WEIGHT, WORD_WEIGHT, fuse};
use crate::index::has_vectors;
use crate::operators::Parsed;
use crate::text::escape_like;
use crate::vectors::literal;
use crate::{Mode, Query, Search, embeddings, matching};

const LANE_BUDGET: Duration = Duration::from_millis(400);
const INSTANT_BUDGET: Duration = Duration::from_millis(200);
const LANE_LIMIT: i64 = 100;
const WORD_CANDIDATES: i64 = 2000;
const VECTOR_LIMIT: i64 = 50;
const FUZZY_BELOW: usize = 10;
const FUZZY_MIN_CHARS: usize = 4;
const NO_WORD: &str = "zzzz";

const FILTER: &str = "d.kind = ANY($3)
    AND ($4::bigint[] IS NULL OR d.author_id = ANY($4))
    AND ($5::bigint IS NULL OR d.modified_at >= $5)
    AND ($6::bigint IS NULL OR d.modified_at < $6)
    AND ($7::text IS NULL OR lower(d.path || '/' || d.title) LIKE $7)";
const TITLES: &str = "SELECT d.id AS doc_id, d.kind, d.ref_id, NULL::bigint AS chunk_id
    FROM search_doc d
    WHERE d.locators && $1 AND {filter}
      AND (d.title_tsv @@ to_tsquery('search_simple', $9) OR lower(d.title) LIKE '%' || $10 || '%' ESCAPE '\\')
    ORDER BY CASE WHEN lower(d.title) = $8 THEN 4
                  WHEN lower(d.title) LIKE $10 || '%' ESCAPE '\\' THEN 3
                  ELSE 2 END DESC,
             d.modified_at DESC
    LIMIT $2";
const LOOSEN: &str = "SELECT set_config('pg_trgm.word_similarity_threshold', '0.5', true)";
const FUZZY: &str = "SELECT c.doc_id, c.kind, c.ref_id, c.chunk_id FROM (
        SELECT d.id AS doc_id, d.kind, d.ref_id, NULL::bigint AS chunk_id, d.title, d.modified_at
        FROM search_doc d
        WHERE d.locators && $1 AND {filter} AND $8 <% lower(d.title)
        LIMIT 500) c
    ORDER BY word_similarity($8, lower(c.title)) DESC, c.modified_at DESC
    LIMIT $2";
const WORDS: &str = "WITH cand AS (
        SELECT c.id, c.doc_id, c.tsv, d.kind, d.ref_id
        FROM search_chunk c JOIN search_doc d ON d.id = c.doc_id
        WHERE c.locators && $1 AND {filter}
          AND c.tsv @@ (websearch_to_tsquery('search_german', $8)
                        || websearch_to_tsquery('search_english', $8))
        LIMIT $9)
    SELECT cand.doc_id, cand.kind, cand.ref_id, cand.id AS chunk_id
    FROM cand
    ORDER BY ts_rank_cd(cand.tsv, websearch_to_tsquery('search_german', $8)
                                  || websearch_to_tsquery('search_english', $8)) DESC
    LIMIT $2";
const BROWSE: &str = "SELECT d.id AS doc_id, d.kind, d.ref_id, NULL::bigint AS chunk_id
    FROM search_doc d WHERE d.locators && $1 AND {filter}
    ORDER BY d.modified_at DESC LIMIT $2";
const SCAN_ON: &str = "SET LOCAL hnsw.iterative_scan = relaxed_order";
const VECTORS: &str = "SELECT c.doc_id, d.kind, d.ref_id, v.chunk_id
    FROM search_chunk_vec v JOIN search_chunk c ON c.id = v.chunk_id
    JOIN search_doc d ON d.id = c.doc_id
    WHERE v.locators && $1 AND v.model = $8 AND {filter}
      AND v.emb <=> $9::text::halfvec < 0.85
    ORDER BY v.emb <=> $9::text::halfvec LIMIT $2";

#[derive(Clone, Debug, Default)]
pub struct Scope {
    pub places: Vec<i64>,
    pub kinds: Vec<i16>,
    pub authors: Option<Vec<i64>>,
    pub after: Option<i64>,
    pub before: Option<i64>,
    pub within: Option<String>,
}

#[derive(Clone, Debug, FromRow)]
pub struct Candidate {
    pub doc_id: i64,
    pub kind: i16,
    pub ref_id: i64,
    pub chunk_id: Option<i64>,
}

#[derive(Default)]
pub struct Found {
    pub titles: Vec<Candidate>,
    pub words: Vec<Candidate>,
    pub vectors: Vec<Candidate>,
    pub is_semantic: bool,
    pub is_late: bool,
}

impl Found {
    pub fn retain(&mut self, is_kept: impl Fn(&Candidate) -> bool) {
        for lane in [&mut self.titles, &mut self.words, &mut self.vectors] {
            lane.retain(&is_kept);
        }
    }

    pub fn fused(&self) -> Vec<Fused> {
        fuse(&[
            (TITLE_WEIGHT, &self.titles),
            (WORD_WEIGHT, &self.words),
            (VECTOR_WEIGHT, &self.vectors),
        ])
    }
}

type Asked<'q> = QueryAs<'q, Postgres, Candidate, PgArguments>;

impl Scope {
    pub const fn is_unfiltered(&self) -> bool {
        self.authors.is_none()
            && self.after.is_none()
            && self.before.is_none()
            && self.within.is_none()
    }

    fn asked<'q>(&'q self, sql: &'q str, limit: i64) -> Asked<'q> {
        sqlx::query_as(sql)
            .bind(&self.places)
            .bind(limit)
            .bind(&self.kinds)
            .bind(&self.authors)
            .bind(self.after)
            .bind(self.before)
            .bind(&self.within)
    }
}

fn filtered(template: &str) -> String {
    template.replace("{filter}", FILTER)
}

fn plain(words: &str) -> String {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    words.join(" ")
}

async fn within<T>(
    budget: Duration,
    lane: &'static str,
    found: impl Future<Output = Result<T>>,
) -> Option<T> {
    match tokio::time::timeout(budget, found).await {
        Ok(Ok(found)) => Some(found),
        Ok(Err(error)) => {
            tracing::warn!(lane, %error, "a part of the search failed");
            None
        }
        Err(_) => None,
    }
}

impl Search {
    pub(crate) async fn lanes(&self, scope: &Scope, parsed: &Parsed, query: &Query) -> Found {
        let words = parsed.words();
        if query.mode == Mode::Instant {
            let budget = query.patience.or_longer(INSTANT_BUDGET);
            let titles = within(budget, "titles", self.title_lane(scope, &words)).await;
            return Found {
                is_late: titles.is_none(),
                titles: titles.unwrap_or_default(),
                ..Found::default()
            };
        }
        let budget = query.patience.or_longer(LANE_BUDGET);
        let (titles, texts, vectors) = tokio::join!(
            within(budget, "titles", self.title_lane(scope, &words)),
            within(budget, "words", self.word_lane(scope, &parsed.text)),
            within(budget, "meaning", self.vector_lane(scope, &words)),
        );
        Found {
            is_late: titles.is_none() || texts.is_none() || vectors.is_none(),
            is_semantic: matches!(vectors, Some(Some(_))),
            titles: titles.unwrap_or_default(),
            words: texts.unwrap_or_default(),
            vectors: vectors.flatten().unwrap_or_default(),
        }
    }

    async fn title_lane(&self, scope: &Scope, words: &str) -> Result<Vec<Candidate>> {
        let plain = plain(words);
        if plain.is_empty() {
            let mut c = self.db.connection().await?;
            let sql = filtered(BROWSE);
            return Ok(scope.asked(&sql, LANE_LIMIT).fetch_all(&mut *c).await?);
        }
        let strict = self.exact_titles(scope, &plain).await?;
        if strict.len() >= FUZZY_BELOW || plain.chars().count() < FUZZY_MIN_CHARS {
            return Ok(strict);
        }
        let similar = self.similar_titles(scope, &plain).await?;
        let is_new = |found: &Candidate| strict.iter().all(|known| known.doc_id != found.doc_id);
        let more: Vec<Candidate> = similar.into_iter().filter(is_new).collect();
        Ok([strict, more].concat())
    }

    async fn exact_titles(&self, scope: &Scope, plain: &str) -> Result<Vec<Candidate>> {
        let prefix = Some(matching(plain)).filter(|prefix| !prefix.is_empty());
        let sql = filtered(TITLES);
        Ok(scope
            .asked(&sql, LANE_LIMIT)
            .bind(plain)
            .bind(prefix.unwrap_or_else(|| NO_WORD.to_owned()))
            .bind(escape_like(plain))
            .fetch_all(&mut *self.db.connection().await?)
            .await?)
    }

    async fn similar_titles(&self, scope: &Scope, plain: &str) -> Result<Vec<Candidate>> {
        let mut tx = self.db.begin();
        let c = tx.conn().await?;
        sqlx::query(LOOSEN).execute(&mut *c).await?;
        let sql = filtered(FUZZY);
        let found = scope
            .asked(&sql, LANE_LIMIT)
            .bind(plain)
            .fetch_all(c)
            .await?;
        tx.commit().await?;
        Ok(found)
    }

    async fn word_lane(&self, scope: &Scope, text: &str) -> Result<Vec<Candidate>> {
        if text.trim().is_empty() {
            return Ok(Vec::new());
        }
        let sql = filtered(WORDS);
        Ok(scope
            .asked(&sql, LANE_LIMIT)
            .bind(text)
            .bind(WORD_CANDIDATES)
            .fetch_all(&mut *self.db.connection().await?)
            .await?)
    }

    async fn vector_lane(&self, scope: &Scope, words: &str) -> Result<Option<Vec<Candidate>>> {
        if !self.has_embedder() || words.trim().is_empty() {
            return Ok(None);
        }
        let Some(model) = self.meaning_model().await? else {
            return Ok(None);
        };
        let Some(vector) = self.vector_of(&model, words).await else {
            return Ok(None);
        };
        let mut tx = self.db.begin();
        let c = tx.conn().await?;
        sqlx::query(SCAN_ON).execute(&mut *c).await?;
        let sql = filtered(VECTORS);
        let found = scope
            .asked(&sql, VECTOR_LIMIT)
            .bind(model)
            .bind(literal(&vector))
            .fetch_all(c)
            .await?;
        tx.commit().await?;
        Ok(Some(found))
    }

    async fn meaning_model(&self) -> Result<Option<String>> {
        let mut c = self.db.connection().await?;
        if !has_vectors(&mut c).await? {
            return Ok(None);
        }
        let settings = embeddings(&mut c).await?;
        Ok(settings.enabled.then_some(settings.model))
    }
}
