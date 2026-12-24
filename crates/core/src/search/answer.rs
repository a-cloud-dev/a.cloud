use futures_util::future::try_join_all;
use std::collections::{HashMap, HashSet};

use sqlx::FromRow;

use super::fuse::Fused;
use super::model::{DateCount, Facets, Group, Hit, KindCount, PersonCount, Snippet};
use super::targets::Target;
use super::{Kind, Search};
use crate::Result;

pub const VERIFY_PER_KIND: usize = 50;
const SNIPPET_OPTIONS: &str =
    "StartSel=\u{1}, StopSel=\u{2}, MaxWords=28, MinWords=10, MaxFragments=1";
const DAY: i64 = 86_400;

#[derive(FromRow)]
struct DocRow {
    id: i64,
    title: String,
    path: String,
    author_id: Option<i64>,
    author_name: Option<String>,
    modified_at: i64,
}

#[derive(FromRow)]
struct SnippetRow {
    id: i64,
    snippet: String,
}

pub fn parse_snippet(marked: &str) -> Snippet {
    let (mut text, mut marks) = (String::new(), Vec::new());
    let (mut count, mut start) = (0usize, None);
    for c in marked.chars() {
        match c {
            '\u{1}' => start = Some(count),
            '\u{2}' => {
                if let Some(from) = start.take() {
                    marks.push((from, count));
                }
            }
            c => {
                text.push(c);
                count += 1;
            }
        }
    }
    Snippet { text, marks }
}

impl Search {
    pub(super) async fn verified(
        &self,
        user: i64,
        fused: &[Fused],
    ) -> Result<(Vec<Fused>, HashMap<Kind, usize>)> {
        let mut pool: HashMap<Kind, usize> = HashMap::new();
        let mut per_kind = Vec::with_capacity(Kind::ALL.len());
        for kind in Kind::ALL {
            let candidates: Vec<&Fused> = fused.iter().filter(|f| f.kind == kind.code()).collect();
            pool.insert(kind, candidates.len());
            let top: Vec<Fused> = candidates
                .into_iter()
                .take(VERIFY_PER_KIND)
                .cloned()
                .collect();
            let ids: Vec<i64> = top.iter().map(|f| f.ref_id).collect();
            per_kind.push((kind, top, ids));
        }
        let allowed_sets = try_join_all(per_kind.iter().map(|(kind, _, ids)| async move {
            if ids.is_empty() {
                Ok(HashSet::new())
            } else {
                self.verify(*kind, user, ids).await
            }
        }))
        .await?;
        let mut kept = Vec::new();
        for ((_, top, _), allowed) in per_kind.into_iter().zip(allowed_sets) {
            kept.extend(top.into_iter().filter(|f| allowed.contains(&f.ref_id)));
        }
        kept.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.doc_id.cmp(&b.doc_id))
        });
        Ok((kept, pool))
    }

    pub(super) async fn hits_for(
        &self,
        verified: &[Fused],
        query: &str,
        with_snippets: bool,
    ) -> Result<Vec<Hit>> {
        if verified.is_empty() {
            return Ok(Vec::new());
        }
        let doc_ids: Vec<i64> = verified.iter().map(|f| f.doc_id).collect();
        let rows_fut = async {
            Ok::<Vec<DocRow>, crate::Error>(
                sqlx::query_as(
                    "SELECT d.id, d.title, d.path, d.author_id, u.display_name AS author_name, d.modified_at
                     FROM search_doc d LEFT JOIN users u ON u.id = d.author_id WHERE d.id = ANY($1)",
                )
                .bind(&doc_ids)
                .fetch_all(&self.db)
                .await?,
            )
        };
        let snippets_fut = async {
            if with_snippets {
                self.snippets(verified, query).await
            } else {
                Ok(HashMap::new())
            }
        };
        let (rows, mut targets, snippets) =
            tokio::try_join!(rows_fut, self.targets(verified), snippets_fut)?;
        let rows: HashMap<i64, DocRow> = rows.into_iter().map(|row| (row.id, row)).collect();
        Ok(verified
            .iter()
            .filter_map(|f| {
                let row = rows.get(&f.doc_id)?;
                Some(Hit {
                    kind: Kind::from_code(f.kind)?,
                    id: f.ref_id,
                    title: row.title.clone(),
                    path: row.path.clone(),
                    snippet: f.chunk_id.and_then(|id| snippets.get(&id).cloned()),
                    author_id: row.author_id,
                    author_name: row.author_name.clone(),
                    modified_at: row.modified_at,
                    score: f.score,
                    target: targets.remove(&(f.kind, f.ref_id)).unwrap_or(Target::None),
                })
            })
            .collect())
    }

    async fn snippets(&self, verified: &[Fused], query: &str) -> Result<HashMap<i64, Snippet>> {
        let ids: Vec<i64> = verified.iter().filter_map(|f| f.chunk_id).collect();
        let rows: Vec<SnippetRow> = sqlx::query_as(
            "SELECT c.id, ts_headline(
                 CASE c.lang WHEN 'german' THEN 'search_german'::regconfig
                             WHEN 'english' THEN 'search_english'::regconfig
                             ELSE 'search_simple'::regconfig END,
                 c.body,
                 websearch_to_tsquery(
                     CASE c.lang WHEN 'german' THEN 'search_german'::regconfig
                                 WHEN 'english' THEN 'search_english'::regconfig
                                 ELSE 'search_simple'::regconfig END, $2),
                 $3) AS snippet
             FROM search_chunk c WHERE c.id = ANY($1)",
        )
        .bind(&ids)
        .bind(query)
        .bind(SNIPPET_OPTIONS)
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.id, parse_snippet(&row.snippet)))
            .collect())
    }
}

pub fn groups_of(hits: &[Hit], pool: &HashMap<Kind, usize>, per_kind: Option<usize>) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for hit in hits {
        let at = groups.iter().position(|g| g.kind == hit.kind);
        let group = match at {
            Some(at) => &mut groups[at],
            None => {
                groups.push(Group {
                    kind: hit.kind,
                    hits: Vec::new(),
                    total: 0,
                    approximate: true,
                });
                let last = groups.len() - 1;
                &mut groups[last]
            }
        };
        group.total += 1;
        if per_kind.is_none_or(|limit| group.hits.len() < limit) {
            group.hits.push(hit.clone());
        }
    }
    for group in &mut groups {
        group.total = group.total.max(pool.get(&group.kind).copied().unwrap_or(0));
    }
    groups
}

pub fn facets_of(hits: &[Hit], pool: &HashMap<Kind, usize>, now: i64) -> Facets {
    let mut kinds: Vec<KindCount> = pool
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(kind, count)| KindCount {
            kind: *kind,
            count: *count,
        })
        .collect();
    kinds.sort_by_key(|entry| (std::cmp::Reverse(entry.count), entry.kind));
    let mut people: HashMap<i64, PersonCount> = HashMap::new();
    for hit in hits {
        if let (Some(id), Some(name)) = (hit.author_id, &hit.author_name) {
            people
                .entry(id)
                .or_insert_with(|| PersonCount {
                    id,
                    name: name.clone(),
                    count: 0,
                })
                .count += 1;
        }
    }
    let mut people: Vec<PersonCount> = people.into_values().collect();
    people.sort_by_key(|entry| (std::cmp::Reverse(entry.count), entry.id));
    people.truncate(10);
    Facets {
        kinds,
        people,
        dates: date_buckets(hits, now),
    }
}

fn date_buckets(hits: &[Hit], now: i64) -> Vec<DateCount> {
    let bounds = [
        ("day", DAY),
        ("week", 7 * DAY),
        ("month", 30 * DAY),
        ("year", 365 * DAY),
    ];
    let mut out: Vec<DateCount> = bounds
        .iter()
        .map(|(label, span)| DateCount {
            label: (*label).to_owned(),
            count: hits.iter().filter(|h| now - h.modified_at <= *span).count(),
        })
        .collect();
    out.retain(|entry| entry.count > 0);
    out
}
