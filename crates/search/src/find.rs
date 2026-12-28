use std::collections::{HashMap, HashSet};
use std::time::Instant;

use acloud_base::{Ctx, Result, escape_like};
use sqlx::{FromRow, PgConnection};

use crate::fuse::Fused;
use crate::judge::Judge;
use crate::lanes::Found;
use crate::late::Late;
use crate::operators::{Parsed, parse};
use crate::page::{Outcome, page};
use crate::pick::Scope;
use crate::snippets::snippets;
use crate::{Among, Answer, Hit, Kind, Mode, Query, Search, Spot, Target};

const MAX_QUERY_CHARS: usize = 200;
const CHECKED_PER_KIND: usize = 50;
const AUTHORS: &str = "SELECT u.id FROM users u WHERE EXISTS (
    SELECT 1 FROM unnest($1::text[]) p
    WHERE lower(u.username) = p OR strpos(lower(u.display_name), p) > 0)";
const ROWS: &str =
    "SELECT d.id, d.title, d.path, d.author_id, u.display_name AS author_name, d.modified_at
    FROM search_doc d LEFT JOIN users u ON u.id = d.author_id WHERE d.id = ANY($1)";

#[derive(FromRow)]
struct Row {
    id: i64,
    title: String,
    path: String,
    author_id: Option<i64>,
    author_name: Option<String>,
    modified_at: i64,
}

type Named = (i16, i64);

struct Asking<'a> {
    ctx: &'a Ctx<'a>,
    among: &'a Among<'a>,
    query: &'a Query,
    parsed: &'a Parsed,
}

impl Search {
    pub async fn find(&self, ctx: &Ctx<'_>, among: &Among<'_>, query: &Query) -> Result<Answer> {
        let started = Instant::now();
        let text: String = query.text.chars().take(MAX_QUERY_CHARS).collect();
        let parsed = parse(&text, query.now);
        let kinds = query.kinds_among(among.kinds, &parsed.kinds, &self.sources);
        let mut late = Late::default();
        let mut outcome = Outcome::default();
        let mut hits = Vec::new();
        if !kinds.is_empty() {
            let asking = Asking {
                ctx,
                among,
                query,
                parsed: &parsed,
            };
            let scope = self.scope(&asking, &kinds, &mut late).await?;
            let found = self.lanes(ctx, &scope, &parsed, query, &mut late).await;
            outcome.is_semantic = found.is_semantic;
            if found.is_late {
                kinds
                    .iter()
                    .filter(|kind| kind.is_indexed())
                    .for_each(|kind| late.add(*kind));
            }
            hits = self.hits(&asking, &scope, found, &mut late).await?;
        }
        if query.mode == Mode::Full
            && let Some(ranked) = self.rerank(&parsed.wording.names, &hits).await
        {
            hits = ranked;
            outcome.is_reranked = true;
        }
        outcome.late = late.into_kinds();
        Ok(page(query, parsed.chips, &hits, outcome, started))
    }

    async fn scope(&self, asking: &Asking<'_>, kinds: &[Kind], late: &mut Late) -> Result<Scope> {
        let Asking { query, parsed, .. } = asking;
        let mut c = self.db.connection().await?;
        let authors = match parsed.people.as_slice() {
            [] => None,
            names => Some(
                sqlx::query_scalar(AUTHORS)
                    .bind(names)
                    .fetch_all(&mut *c)
                    .await?,
            ),
        };
        let within = query.within.as_ref().or(parsed.within.as_ref());
        let closed = asking.among.closed;
        let mut scope = Scope {
            authors,
            after: query.after.max(parsed.after),
            before: [query.before, parsed.before].into_iter().flatten().min(),
            within: within.map(|text| format!("%{}%", escape_like(&text.to_lowercase()))),
            closed_kinds: closed.iter().map(|(kind, _)| kind.code()).collect(),
            closed_paths: closed.iter().map(|(_, path)| path.clone()).collect(),
            unwanted: parsed.wording.unwanted.clone(),
            ..Scope::default()
        };
        let mut judge = self.judge(&mut c, asking.ctx, late);
        for kind in kinds {
            if let Some(places) = judge.places(*kind).await {
                scope.kinds.push(kind.code());
                scope.places.extend(places);
            }
        }
        scope.places.sort_unstable();
        scope.places.dedup();
        Ok(scope)
    }

    pub(crate) const fn judge<'a>(
        &'a self,
        c: &'a mut PgConnection,
        ctx: &'a Ctx<'a>,
        late: &'a mut Late,
    ) -> Judge<'a> {
        Judge {
            c,
            ctx,
            sources: &self.sources,
            late,
        }
    }

    async fn hits(
        &self,
        asking: &Asking<'_>,
        scope: &Scope,
        mut found: Found,
        late: &mut Late,
    ) -> Result<Vec<Hit>> {
        let mut c = self.db.connection().await?;
        let mut judge = self.judge(&mut c, asking.ctx, late);
        let mut rows = rows(judge.c, &found).await?;
        found.retain(|one| {
            let row = rows.get(&one.doc_id);
            let kind = Kind::from_code(one.kind);
            row.zip(kind)
                .is_some_and(|(row, kind)| asking.among.is_open(kind, &row.path))
        });
        let (kept, mut spots) = seen(&mut judge, &scope.places, &found.fused()).await;
        found.retain(|one| kept.contains(&(one.kind, one.ref_id)));
        let left = found.fused();
        let mut marked = HashMap::new();
        if asking.query.mode == Mode::Full {
            let chunks: Vec<i64> = left.iter().filter_map(|one| one.chunk_id).collect();
            marked = snippets(judge.c, &chunks, &asking.parsed.wording.text).await?;
        }
        let indexed = left.into_iter().filter_map(|one| {
            let row = rows.remove(&one.doc_id)?;
            let spot = spots.remove(&(one.kind, one.ref_id)).unwrap_or(Spot {
                path: row.path,
                target: Target::None,
            });
            Some(Hit {
                kind: Kind::from_code(one.kind)?,
                id: one.ref_id,
                title: row.title,
                path: spot.path,
                snippet: one.chunk_id.and_then(|id| marked.remove(&id)),
                author_id: row.author_id,
                author_name: row.author_name,
                modified_at: row.modified_at,
                score: one.score,
                target: spot.target,
            })
        });
        let named = named(&mut judge, asking, scope).await;
        let mut hits: Vec<Hit> = indexed.chain(named).collect();
        hits.retain(|hit| !judge.late.has_failed(hit.kind));
        Ok(hits)
    }
}

async fn named(judge: &mut Judge<'_>, asking: &Asking<'_>, scope: &Scope) -> Vec<Hit> {
    let mut hits = Vec::new();
    if !scope.is_unfiltered() {
        return hits;
    }
    let wording = &asking.parsed.wording;
    for kind in scope.kinds.iter().filter_map(|code| Kind::from_code(*code)) {
        let named = judge.named(kind, &wording.names).await;
        let is_open = |hit: &Hit| wording.fits(&hit.title) && asking.among.is_open(kind, &hit.path);
        hits.extend(named.into_iter().filter(is_open));
    }
    hits
}

async fn rows(c: &mut PgConnection, found: &Found) -> Result<HashMap<i64, Row>> {
    let docs: Vec<i64> = found.fused().iter().map(|one| one.doc_id).collect();
    if docs.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<Row> = sqlx::query_as(ROWS).bind(&docs).fetch_all(c).await?;
    Ok(rows.into_iter().map(|row| (row.id, row)).collect())
}

async fn seen(
    judge: &mut Judge<'_>,
    places: &[i64],
    fused: &[Fused],
) -> (HashSet<Named>, HashMap<Named, Spot>) {
    let mut kept = HashSet::new();
    let mut spots = HashMap::new();
    for kind in Kind::ALL {
        let code = kind.code();
        let ids: Vec<i64> = fused
            .iter()
            .filter(|one| one.kind == code)
            .map(|one| one.ref_id)
            .take(CHECKED_PER_KIND)
            .collect();
        if ids.is_empty() {
            continue;
        }
        let visible = judge.visible(kind, &ids).await;
        let ids: Vec<i64> = ids.into_iter().filter(|id| visible.contains(id)).collect();
        if let Some(found) = judge.spots(kind, places, &ids).await {
            kept.extend(ids.into_iter().map(|id| (code, id)));
            spots.extend(found.into_iter().map(|(id, spot)| ((code, id), spot)));
        }
    }
    (kept, spots)
}
