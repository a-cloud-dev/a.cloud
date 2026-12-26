use sqlx::FromRow;

use super::embed::literal;
use super::store::vectors_present;
use super::{Kind, Search};
use crate::Result;
use acloud_base::escape_like;

pub const LANE_LIMIT: i64 = 100;
pub const WORD_CANDIDATES: i64 = 2000;
pub const VECTOR_LIMIT: i64 = 50;

#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub kinds: Option<Vec<i16>>,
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

const FILTER: &str = "($3::smallint[] IS NULL OR d.kind = ANY($3))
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
const FUZZY: &str = "SELECT c.doc_id, c.kind, c.ref_id, c.chunk_id FROM (
        SELECT d.id AS doc_id, d.kind, d.ref_id, NULL::bigint AS chunk_id, d.title, d.modified_at
        FROM search_doc d
        WHERE d.locators && $1 AND {filter} AND $8 <% lower(d.title)
        LIMIT 500) c
    ORDER BY word_similarity($8, lower(c.title)) DESC, c.modified_at DESC
    LIMIT $2";
const FUZZY_BELOW: usize = 10;
const FUZZY_MIN_CHARS: usize = 4;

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

const VECTORS: &str = "SELECT c.doc_id, d.kind, d.ref_id, v.chunk_id
    FROM search_chunk_vec v JOIN search_chunk c ON c.id = v.chunk_id
    JOIN search_doc d ON d.id = c.doc_id
    WHERE v.locators && $1 AND v.model = $8 AND {filter}
      AND v.emb <=> $9::text::halfvec < 0.85
    ORDER BY v.emb <=> $9::text::halfvec LIMIT $2";

pub fn prefix_query(words: &str) -> String {
    let parts: Vec<String> = words
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(8)
        .map(|word| format!("{}:*", word.to_lowercase()))
        .collect();
    parts.join(" & ")
}

fn plain(words: &str) -> String {
    words
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

impl Search {
    fn shaped(&self, template: &str) -> String {
        template.replace("{filter}", FILTER)
    }

    async fn titles_with(
        &self,
        granted: &[i64],
        filter: &Filter,
        plain: &str,
        fuzzy: bool,
    ) -> Result<Vec<Candidate>> {
        let sql = self.shaped(if fuzzy { FUZZY } else { TITLES });
        if !fuzzy {
            let prefix = prefix_query(plain);
            let found = sqlx::query_as(&sql)
                .bind(granted)
                .bind(LANE_LIMIT)
                .bind(&filter.kinds)
                .bind(&filter.authors)
                .bind(filter.after)
                .bind(filter.before)
                .bind(&filter.within)
                .bind(plain)
                .bind(if prefix.is_empty() {
                    "zzzz".to_owned()
                } else {
                    prefix
                })
                .bind(escape_like(plain))
                .fetch_all(&self.db)
                .await?;
            return Ok(found);
        }
        let mut tx = self.db.begin().await?;
        sqlx::query("SELECT set_config('pg_trgm.word_similarity_threshold', '0.5', true)")
            .execute(&mut *tx)
            .await?;
        let found = sqlx::query_as(&sql)
            .bind(granted)
            .bind(LANE_LIMIT)
            .bind(&filter.kinds)
            .bind(&filter.authors)
            .bind(filter.after)
            .bind(filter.before)
            .bind(&filter.within)
            .bind(plain)
            .fetch_all(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(found)
    }

    pub(super) async fn title_lane(
        &self,
        granted: &[i64],
        filter: &Filter,
        words: &str,
    ) -> Result<Vec<Candidate>> {
        let plain = plain(words);
        if plain.is_empty() {
            return Ok(sqlx::query_as(&self.shaped(BROWSE))
                .bind(granted)
                .bind(LANE_LIMIT)
                .bind(&filter.kinds)
                .bind(&filter.authors)
                .bind(filter.after)
                .bind(filter.before)
                .bind(&filter.within)
                .fetch_all(&self.db)
                .await?);
        }
        let strict = self.titles_with(granted, filter, &plain, false).await?;
        if strict.len() >= FUZZY_BELOW || plain.chars().count() < FUZZY_MIN_CHARS {
            return Ok(strict);
        }
        let mut merged = strict;
        for candidate in self.titles_with(granted, filter, &plain, true).await? {
            if !merged.iter().any(|known| known.doc_id == candidate.doc_id) {
                merged.push(candidate);
            }
        }
        Ok(merged)
    }

    pub(super) async fn word_lane(
        &self,
        granted: &[i64],
        filter: &Filter,
        text: &str,
    ) -> Result<Vec<Candidate>> {
        if text.trim().is_empty() {
            return Ok(Vec::new());
        }
        Ok(sqlx::query_as(&self.shaped(WORDS))
            .bind(granted)
            .bind(LANE_LIMIT)
            .bind(&filter.kinds)
            .bind(&filter.authors)
            .bind(filter.after)
            .bind(filter.before)
            .bind(&filter.within)
            .bind(text)
            .bind(WORD_CANDIDATES)
            .fetch_all(&self.db)
            .await?)
    }

    pub(super) async fn vector_lane(
        &self,
        granted: &[i64],
        filter: &Filter,
        words: &str,
    ) -> Result<Option<Vec<Candidate>>> {
        if !self.has_embedder() {
            return Ok(None);
        }
        let mut connection = self.db.acquire().await?;
        if words.trim().is_empty() || !vectors_present(&mut connection).await? {
            return Ok(None);
        }
        let Some(vector) = self.embed_query(words).await else {
            return Ok(None);
        };
        let model = self.embedding_settings().await?.model;
        let mut tx = sqlx::Connection::begin(&mut *connection).await?;
        sqlx::query("SET LOCAL hnsw.iterative_scan = relaxed_order")
            .execute(&mut *tx)
            .await?;
        let found = sqlx::query_as(&self.shaped(VECTORS))
            .bind(granted)
            .bind(VECTOR_LIMIT)
            .bind(&filter.kinds)
            .bind(&filter.authors)
            .bind(filter.after)
            .bind(filter.before)
            .bind(&filter.within)
            .bind(model)
            .bind(literal(&vector))
            .fetch_all(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Some(found))
    }

    pub(super) async fn people_lane(&self, words: &str) -> Result<Vec<i64>> {
        let plain = plain(words);
        if plain.is_empty() {
            return Ok(Vec::new());
        }
        Ok(sqlx::query_scalar(
            "SELECT u.id FROM users u
             WHERE NOT u.is_disabled AND NOT u.is_team
               AND lower(u.username || ' ' || u.display_name || ' ' || CASE WHEN u.email_confirmed THEN u.email ELSE '' END) LIKE '%' || $1 || '%' ESCAPE '\\'
             ORDER BY (lower(u.display_name) LIKE $1 || '%' ESCAPE '\\') DESC, lower(u.display_name) LIMIT 20",
        )
        .bind(escape_like(&plain))
        .fetch_all(&self.db)
        .await?)
    }

    pub(super) async fn resolve_people(&self, names: &[String]) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT u.id FROM users u WHERE EXISTS (
                 SELECT 1 FROM unnest($1::text[]) p
                 WHERE lower(u.username) = p OR strpos(lower(u.display_name), p) > 0)",
        )
        .bind(names)
        .fetch_all(&self.db)
        .await?)
    }
}

pub fn kind_codes(kinds: &[Kind]) -> Option<Vec<i16>> {
    (!kinds.is_empty()).then(|| kinds.iter().map(|kind| kind.code()).collect())
}
