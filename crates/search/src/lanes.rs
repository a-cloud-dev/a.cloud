use std::time::Duration;

use acloud_base::{Ctx, Result, escape_like};
use tokio::time::Instant;

use crate::fuse::{Fused, TITLE_WEIGHT, VECTOR_WEIGHT, WORD_WEIGHT, fuse};
use crate::index::has_vectors;
use crate::late::Late;
use crate::operators::Parsed;
use crate::pick::{Candidate, Lane, Looking, Picked, Scope, within};
use crate::vectors::literal;
use crate::{Mode, Query, Search, Wording, embeddings, matching};

const LANE_BUDGET: Duration = Duration::from_millis(400);
const INSTANT_BUDGET: Duration = Duration::from_millis(200);
const LANE_LIMIT: usize = 100;
const VECTOR_LIMIT: usize = 50;
const FUZZY_BELOW: usize = 10;
const FUZZY_MIN_CHARS: usize = 4;
const NO_WORD: &str = "zzzz";

const FILTER: &str = "d.kind = ANY($3)
    AND ($4::bigint[] IS NULL OR d.author_id = ANY($4))
    AND ($5::bigint IS NULL OR d.modified_at >= $5)
    AND ($6::bigint IS NULL OR d.modified_at < $6)
    AND ($7::text IS NULL OR lower({shown_path}) LIKE $7)
    AND NOT EXISTS (SELECT 1 FROM unnest($8::smallint[], $9::text[]) AS closed (kind, path)
                    WHERE d.kind = closed.kind AND d.path ^@ closed.path)
    AND NOT EXISTS (SELECT 1 FROM unnest($10::bigint[]) AS passed (id) WHERE passed.id = d.id)
    AND ($11::text IS NULL OR NOT search_doc_has(d.id, d.title, $11))";
const SHOWN_PATH: &str = "CASE
    WHEN d.locators[1] >> 56 <> 2 OR d.locators[cardinality(d.locators)] = ANY($1)
        THEN d.path || '/' || d.title
    ELSE (SELECT '/' || array_to_string(folders[cardinality(folders) + 2 - nearest:] || d.title, '/')
        FROM string_to_array(d.path, '/') AS folders,
             (SELECT min(above) AS nearest FROM unnest(d.locators) WITH ORDINALITY AS up (place, above)
              WHERE place = ANY($1)) seen)
    END";
const TITLES: &str = "SELECT d.id AS doc_id, d.kind, d.ref_id, NULL::bigint AS chunk_id
    FROM search_doc d
    WHERE d.locators && $1 AND {filter}
      AND (d.title_tsv @@ to_tsquery('search_simple', $13) OR lower(d.title) LIKE '%' || $14 || '%' ESCAPE '\\')
      AND ($15 = '' OR search_name_has(d.title, $15))
    ORDER BY CASE WHEN lower(d.title) = $12 THEN 4
                  WHEN lower(d.title) LIKE $14 || '%' ESCAPE '\\' THEN 3
                  ELSE 2 END DESC,
             d.modified_at DESC
    LIMIT $2";
const LOOSEN: &str = "SELECT set_config('pg_trgm.word_similarity_threshold', '0.5', true)";
const FUZZY: &str = "SELECT c.doc_id, c.kind, c.ref_id, c.chunk_id FROM (
        SELECT d.id AS doc_id, d.kind, d.ref_id, NULL::bigint AS chunk_id, d.title, d.modified_at
        FROM search_doc d
        WHERE d.locators && $1 AND {filter} AND $12 <% lower(d.title)
          AND ($13 = '' OR search_name_has(d.title, $13))
        LIMIT 400 + $2) c
    ORDER BY word_similarity($12, lower(c.title)) DESC, c.modified_at DESC
    LIMIT $2";
const WORDS: &str = "WITH cand AS (
        SELECT c.id, c.doc_id, c.tsv, d.kind, d.ref_id
        FROM search_chunk c JOIN search_doc d ON d.id = c.doc_id
        WHERE c.locators && $1 AND {filter}
          AND c.tsv @@ (websearch_to_tsquery('search_german', $12)
                        || websearch_to_tsquery('search_english', $12))
        LIMIT 1900 + $2)
    SELECT cand.doc_id, cand.kind, cand.ref_id, cand.id AS chunk_id
    FROM cand
    ORDER BY ts_rank_cd(cand.tsv, websearch_to_tsquery('search_german', $12)
                                  || websearch_to_tsquery('search_english', $12)) DESC
    LIMIT $2";
const BROWSE: &str = "SELECT d.id AS doc_id, d.kind, d.ref_id, NULL::bigint AS chunk_id
    FROM search_doc d WHERE d.locators && $1 AND {filter}
    ORDER BY d.modified_at DESC LIMIT $2";
const SCAN_ON: &str = "SET LOCAL hnsw.iterative_scan = relaxed_order";
const VECTORS: &str = "SELECT c.doc_id, d.kind, d.ref_id, v.chunk_id
    FROM search_chunk_vec v JOIN search_chunk c ON c.id = v.chunk_id
    JOIN search_doc d ON d.id = c.doc_id
    WHERE v.locators && $1 AND v.model = $12 AND {filter}
      AND v.emb <=> $13::text::halfvec < 0.85
    ORDER BY v.emb <=> $13::text::halfvec LIMIT $2";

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

fn plain(words: &str) -> String {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    words.join(" ")
}

fn lane(name: &'static str, sql: &str, words: Vec<String>) -> Lane {
    Lane {
        name,
        setup: None,
        sql: sql
            .replace("{filter}", FILTER)
            .replace("{shown_path}", SHOWN_PATH),
        limit: LANE_LIMIT,
        is_by_text: false,
        words,
    }
}

impl Search {
    pub(crate) async fn lanes(
        &self,
        ctx: &Ctx<'_>,
        scope: &Scope,
        parsed: &Parsed,
        query: &Query,
        late: &mut Late,
    ) -> Found {
        let wording = &parsed.wording;
        let usual = match query.mode {
            Mode::Instant => INSTANT_BUDGET,
            Mode::Full => LANE_BUDGET,
        };
        let looking = Looking {
            ctx,
            scope,
            until: Instant::now() + query.patience.or_longer(usual),
        };
        if query.mode == Mode::Instant {
            let titles = self.title_lane(&looking, wording).await;
            late.join(titles.late);
            return Found {
                is_late: titles.is_late,
                titles: titles.found,
                ..Found::default()
            };
        }
        let (titles, texts, vectors) = tokio::join!(
            self.title_lane(&looking, wording),
            self.word_lane(&looking, &wording.text),
            self.vector_lane(&looking, wording),
        );
        let is_semantic = vectors.is_some();
        let vectors = vectors.unwrap_or_default();
        let is_late = titles.is_late || texts.is_late || vectors.is_late;
        for lane in [titles.late, texts.late, vectors.late] {
            late.join(lane);
        }
        Found {
            titles: titles.found,
            words: texts.found,
            vectors: vectors.found,
            is_semantic,
            is_late,
        }
    }

    async fn title_lane(&self, looking: &Looking<'_>, wording: &Wording) -> Picked {
        let plain = plain(&wording.names);
        if plain.is_empty() {
            return self
                .pick(looking, &lane("browse", BROWSE, Vec::new()))
                .await;
        }
        let prefix = Some(matching(&plain)).filter(|prefix| !prefix.is_empty());
        let prefix = prefix.unwrap_or_else(|| NO_WORD.to_owned());
        let asked = vec![
            plain.clone(),
            prefix,
            escape_like(&plain),
            wording.phrases.clone(),
        ];
        let strict = self.pick(looking, &lane("titles", TITLES, asked)).await;
        let is_enough =
            strict.found.len() >= FUZZY_BELOW || plain.chars().count() < FUZZY_MIN_CHARS;
        if strict.is_late || is_enough {
            return strict;
        }
        let similar = Lane {
            setup: Some(LOOSEN),
            ..lane(
                "similar titles",
                FUZZY,
                vec![plain, wording.phrases.clone()],
            )
        };
        strict.with(self.pick(looking, &similar).await)
    }

    async fn word_lane(&self, looking: &Looking<'_>, text: &str) -> Picked {
        if text.trim().is_empty() {
            return Picked::default();
        }
        let words = Lane {
            is_by_text: true,
            ..lane("words", WORDS, vec![text.to_owned()])
        };
        self.pick(looking, &words).await
    }

    async fn vector_lane(&self, looking: &Looking<'_>, wording: &Wording) -> Option<Picked> {
        if !wording.phrases.is_empty() {
            return None;
        }
        let asked = match within(looking.until, "meaning", self.meaning(&wording.names)).await {
            Some(asked) => asked?,
            None => return Some(Picked::late()),
        };
        let nearest = Lane {
            setup: Some(SCAN_ON),
            limit: VECTOR_LIMIT,
            is_by_text: true,
            ..lane("meaning", VECTORS, asked)
        };
        Some(self.pick(looking, &nearest).await)
    }

    async fn meaning(&self, words: &str) -> Result<Option<Vec<String>>> {
        if !self.has_embedder() || words.trim().is_empty() {
            return Ok(None);
        }
        let Some(model) = self.meaning_model().await? else {
            return Ok(None);
        };
        let vector = self.vector_of(&model, words).await;
        Ok(vector.map(|vector| vec![model, literal(&vector)]))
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
