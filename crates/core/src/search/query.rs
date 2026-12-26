use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use acloud_base::{Ctx, Gate, Lens, only};
use acloud_files::{Permissions, Which, find};
use sqlx::FromRow;

use super::answer::{facets_of, groups_of};
use super::fuse::{Fused, TITLE_WEIGHT, VECTOR_WEIGHT, WORD_WEIGHT, fuse};
use super::lanes::{Candidate, Filter, kind_codes};
use super::model::{Answer, Facets, Group, Hit, Mode, Request};
use super::operators::{self, Parsed};
use super::targets::Target;
use super::{Kind, Search};
use crate::Result;
use crate::access::{
    TargetKind, TrustContext, ZoneSnapshot, allowed_search_kinds, decide, plugin_id_from_path,
};
use acloud_base::escape_like;

const LANE_BUDGET: Duration = Duration::from_millis(400);
const INSTANT_BUDGET: Duration = Duration::from_millis(200);
const MAX_QUERY_CHARS: usize = 200;
const INSTANT_PER_KIND: usize = 3;
const MAX_OFFSET: usize = 300;

#[derive(FromRow)]
struct PersonRow {
    id: i64,
    display_name: String,
    username: String,
}

fn narrowed(request: &Request, parsed: &Parsed) -> Vec<Kind> {
    match (request.kinds.is_empty(), parsed.kinds.is_empty()) {
        (true, _) => parsed.kinds.clone(),
        (false, true) => request.kinds.clone(),
        (false, false) => request
            .kinds
            .iter()
            .filter(|kind| parsed.kinds.contains(kind))
            .copied()
            .collect(),
    }
}

fn pick<T: Ord + Copy>(a: Option<T>, b: Option<T>, larger: bool) -> Option<T> {
    match (a, b) {
        (Some(x), Some(y)) => Some(if larger { x.max(y) } else { x.min(y) }),
        (x, y) => x.or(y),
    }
}

impl Search {
    async fn filter_for(
        &self,
        request: &Request,
        parsed: &Parsed,
        kinds: &[Kind],
    ) -> Result<Filter> {
        let authors = if parsed.people.is_empty() {
            None
        } else {
            Some(self.resolve_people(&parsed.people).await?)
        };
        let within = request
            .within
            .clone()
            .or_else(|| parsed.within.clone())
            .map(|text| format!("%{}%", escape_like(&text.to_lowercase())));
        let mut codes = kind_codes(kinds);
        if kinds.is_empty() && request.kinds.is_empty() && parsed.kinds.is_empty() {
            codes = None;
        }
        Ok(Filter {
            kinds: codes,
            authors,
            after: pick(request.after, parsed.after, true),
            before: pick(request.before, parsed.before, false),
            within,
        })
    }

    pub async fn search_in_trust(
        &self,
        request: &Request,
        snapshot: &ZoneSnapshot,
        trust: &TrustContext,
    ) -> Result<Answer> {
        let allowed = allowed_search_kinds(snapshot, trust);
        let mut answer = self.search_in_zone(request, &allowed).await?;
        for group in &mut answer.groups {
            if group.kind == Kind::Plugin {
                group.hits.retain(|hit| {
                    plugin_id_from_path(&hit.path).is_some_and(|id| {
                        decide(snapshot, trust, TargetKind::Plugin, id).is_allowed()
                    })
                });
                group.total = group.hits.len();
            }
        }
        answer.groups.retain(|group| !group.hits.is_empty());
        let plugin_count = answer
            .groups
            .iter()
            .find(|g| g.kind == Kind::Plugin)
            .map_or(0, |g| g.total);
        answer
            .facets
            .kinds
            .retain(|k| k.kind != Kind::Plugin || plugin_count > 0);
        if let Some(facet) = answer
            .facets
            .kinds
            .iter_mut()
            .find(|k| k.kind == Kind::Plugin)
        {
            facet.count = plugin_count;
        }
        Ok(answer)
    }

    pub async fn search_in_zone(&self, request: &Request, allowed: &[Kind]) -> Result<Answer> {
        let started = Instant::now();
        let query: String = request.query.chars().take(MAX_QUERY_CHARS).collect();
        let parsed = operators::parse(&query, request.now);
        if allowed.is_empty() {
            return Ok(empty(parsed, started));
        }
        let mut scoped = request.clone();
        scoped.kinds = if request.kinds.is_empty() {
            allowed.to_vec()
        } else {
            request
                .kinds
                .iter()
                .filter(|kind| allowed.contains(kind))
                .copied()
                .collect()
        };
        if scoped.kinds.is_empty() {
            return Ok(empty(parsed, started));
        }
        self.search(&scoped).await
    }

    pub async fn search(&self, request: &Request) -> Result<Answer> {
        let started = Instant::now();
        let query: String = request.query.chars().take(MAX_QUERY_CHARS).collect();
        let parsed = operators::parse(&query, request.now);
        let wanted = narrowed(request, &parsed);
        let restricted = !request.kinds.is_empty() || !parsed.kinds.is_empty();
        if restricted && wanted.is_empty() {
            return Ok(empty(parsed, started));
        }
        let filter = self.filter_for(request, &parsed, &wanted).await?;
        let granted = self.granted(request.user).await?;
        let usual = if request.mode == Mode::Instant {
            INSTANT_BUDGET
        } else {
            LANE_BUDGET
        };
        let (titles, words, vectors) = self
            .run_lanes(
                request,
                &granted,
                &filter,
                &parsed,
                request.patience.or_longer(usual),
            )
            .await;
        let mut late = Vec::new();
        let titles = lane_or_late(titles, &mut late, &wanted);
        let words = lane_or_late(words, &mut late, &wanted);
        let semantic = matches!(vectors, Some(Ok(Some(_))));
        if request.mode == Mode::Full && vectors.is_none() {
            name_late(&mut late, &wanted);
        }
        let vectors = vectors.and_then(Result::ok).flatten().unwrap_or_default();
        let fused = self.fused(request.user, titles, words, vectors).await?;
        let (verified, mut pool) = self.verified(request.user, &fused).await?;
        let mut hits = self
            .hits_for(
                &verified,
                &parsed.words_and_phrases(),
                request.mode == Mode::Full,
            )
            .await?;
        let people = self
            .person_hits(request, &parsed, &wanted, &filter, &mut pool)
            .await?;
        hits.extend(people);
        let reranked =
            request.mode == Mode::Full && self.rerank_hits(&parsed.words(), &mut hits).await;
        let outcome = Outcome {
            semantic,
            reranked,
            late,
        };
        Ok(page(request, parsed, hits, pool, outcome, started))
    }

    async fn unreadable(&self, user: i64, files: &[i64]) -> Result<HashSet<i64>> {
        let mut c = self.base.connection().await?;
        let ctx = Ctx::person(user, &self.iam);
        let lens = only(self.iam.lenses(&mut c, &[ctx.actor]).await?)?;
        if files.is_empty() || lens == Lens::new(|held| held) {
            return Ok(HashSet::new());
        }
        let found = find(&mut c, &ctx, Which::Ids(files)).await?;
        Ok(found
            .into_iter()
            .filter(|entry| !entry.permissions.allows(Permissions::READ))
            .map(|entry| entry.node.id)
            .collect())
    }

    async fn fused(
        &self,
        user: i64,
        titles: Vec<Candidate>,
        mut words: Vec<Candidate>,
        mut vectors: Vec<Candidate>,
    ) -> Result<Vec<Fused>> {
        let is_file = |found: &Candidate| found.kind == Kind::File.code();
        let by_content = words.iter().chain(&vectors);
        let files: Vec<i64> = by_content
            .filter(|found| is_file(found))
            .map(|found| found.ref_id)
            .collect();
        let hidden = self.unreadable(user, &files).await?;
        for lane in [&mut words, &mut vectors] {
            lane.retain(|found| !is_file(found) || !hidden.contains(&found.ref_id));
        }
        Ok(fuse(&[
            (TITLE_WEIGHT, &titles),
            (WORD_WEIGHT, &words),
            (VECTOR_WEIGHT, &vectors),
        ]))
    }

    async fn run_lanes(
        &self,
        request: &Request,
        granted: &[i64],
        filter: &Filter,
        parsed: &Parsed,
        budget: Duration,
    ) -> (
        LaneResult,
        LaneResult,
        Option<Result<Option<Vec<Candidate>>>>,
    ) {
        let words = parsed.words();
        let text = parsed.text.clone();
        let full = request.mode == Mode::Full;
        let titles = tokio::time::timeout(budget, self.title_lane(granted, filter, &words));
        let word_lane = async {
            if full {
                Some(tokio::time::timeout(budget, self.word_lane(granted, filter, &text)).await)
            } else {
                None
            }
        };
        let vector_lane = async {
            if full {
                tokio::time::timeout(budget, self.vector_lane(granted, filter, &words))
                    .await
                    .ok()
            } else {
                None
            }
        };
        let (titles, word_result, vectors) = tokio::join!(titles, word_lane, vector_lane);
        (Some(titles), word_result, vectors)
    }

    async fn person_hits(
        &self,
        request: &Request,
        parsed: &Parsed,
        wanted: &[Kind],
        filter: &Filter,
        pool: &mut HashMap<Kind, usize>,
    ) -> Result<Vec<Hit>> {
        let only_directory_filters = filter.authors.is_none()
            && filter.after.is_none()
            && filter.before.is_none()
            && filter.within.is_none();
        if !only_directory_filters || (!wanted.is_empty() && !wanted.contains(&Kind::Person)) {
            return Ok(Vec::new());
        }
        let ids = self.people_lane(&parsed.words()).await?;
        let allowed = self.verify(Kind::Person, request.user, &ids).await?;
        let ids: Vec<i64> = ids.into_iter().filter(|id| allowed.contains(id)).collect();
        pool.insert(Kind::Person, ids.len());
        let rows: Vec<PersonRow> =
            sqlx::query_as("SELECT id, display_name, username FROM users WHERE id = ANY($1)")
                .bind(&ids)
                .fetch_all(&self.db)
                .await?;
        let mut hits: Vec<Hit> = rows
            .into_iter()
            .map(|row| Hit {
                kind: Kind::Person,
                id: row.id,
                title: row.display_name,
                path: row.username,
                snippet: None,
                author_id: None,
                author_name: None,
                modified_at: 0,
                score: 0.0,
                target: Target::None,
            })
            .collect();
        hits.sort_by_key(|hit| ids.iter().position(|id| *id == hit.id));
        Ok(hits)
    }
}

type LaneResult = Option<std::result::Result<Result<Vec<Candidate>>, tokio::time::error::Elapsed>>;

fn name_late(late: &mut Vec<Kind>, wanted: &[Kind]) {
    let kinds: Vec<Kind> = if wanted.is_empty() {
        Kind::ALL.into_iter().filter(|k| k.is_indexed()).collect()
    } else {
        wanted.to_vec()
    };
    for kind in kinds {
        if !late.contains(&kind) {
            late.push(kind);
        }
    }
}

fn lane_or_late(lane: LaneResult, late: &mut Vec<Kind>, wanted: &[Kind]) -> Vec<Candidate> {
    match lane {
        Some(Ok(Ok(found))) => found,
        Some(_) => {
            name_late(late, wanted);
            Vec::new()
        }
        None => Vec::new(),
    }
}

fn empty(parsed: Parsed, started: Instant) -> Answer {
    Answer {
        groups: Vec::new(),
        facets: Facets::default(),
        parsed: parsed.chips,
        semantic: false,
        reranked: false,
        late: Vec::new(),
        took_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        next_offset: None,
    }
}

struct Outcome {
    semantic: bool,
    reranked: bool,
    late: Vec<Kind>,
}

fn page(
    request: &Request,
    parsed: Parsed,
    hits: Vec<Hit>,
    pool: HashMap<Kind, usize>,
    outcome: Outcome,
    started: Instant,
) -> Answer {
    let facets = facets_of(&hits, &pool, request.now);
    let (groups, next_offset): (Vec<Group>, Option<usize>) = if request.mode == Mode::Instant {
        let per_kind = request.limit.clamp(1, INSTANT_PER_KIND);
        (groups_of(&hits, &pool, Some(per_kind)), None)
    } else {
        let offset = request.offset.min(MAX_OFFSET);
        let limit = request.limit.clamp(1, 50);
        let slice: Vec<Hit> = hits.iter().skip(offset).take(limit).cloned().collect();
        let more = hits.len() > offset + limit;
        (
            groups_of(&slice, &pool, None),
            more.then_some(offset + limit),
        )
    };
    Answer {
        groups,
        facets,
        parsed: parsed.chips,
        semantic: outcome.semantic,
        reranked: outcome.reranked,
        late: outcome.late,
        took_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        next_offset,
    }
}
