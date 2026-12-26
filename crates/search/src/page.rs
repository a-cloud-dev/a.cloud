use std::cmp::Reverse;
use std::collections::HashMap;
use std::time::Instant;

use crate::{
    Answer, Chip, DateCount, Facets, Group, Hit, Kind, KindCount, Mode, PersonCount, Query,
};

const INSTANT_PER_KIND: usize = 3;
const MAX_LIMIT: usize = 50;
const MAX_OFFSET: usize = 300;
const MAX_PEOPLE: usize = 10;
const DAY: i64 = 86_400;
const SPANS: [(&str, i64); 4] = [
    ("day", DAY),
    ("week", 7 * DAY),
    ("month", 30 * DAY),
    ("year", 365 * DAY),
];

#[derive(Default)]
pub struct Outcome {
    pub is_semantic: bool,
    pub is_reranked: bool,
    pub late: Vec<Kind>,
}

pub fn page(
    query: &Query,
    parsed: Vec<Chip>,
    hits: &[Hit],
    outcome: Outcome,
    started: Instant,
) -> Answer {
    let (groups, next_offset) = match query.mode {
        Mode::Instant => {
            let per_kind = query.limit.clamp(1, INSTANT_PER_KIND);
            (groups_of(hits, hits, per_kind), None)
        }
        Mode::Full => {
            let from = query.offset.min(MAX_OFFSET).min(hits.len());
            let to = from + query.limit.clamp(1, MAX_LIMIT);
            let shown = &hits[from..to.min(hits.len())];
            let next = (hits.len() > to).then_some(to);
            (groups_of(shown, hits, MAX_LIMIT), next)
        }
    };
    Answer {
        groups,
        facets: facets_of(hits, query.now),
        parsed,
        semantic: outcome.is_semantic,
        reranked: outcome.is_reranked,
        late: outcome.late,
        took_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        next_offset,
    }
}

fn of_kind(hits: &[Hit], kind: Kind) -> impl Iterator<Item = &Hit> {
    hits.iter().filter(move |hit| hit.kind == kind)
}

fn groups_of(shown: &[Hit], all: &[Hit], per_kind: usize) -> Vec<Group> {
    let mut kinds: Vec<Kind> = Vec::new();
    for hit in shown {
        if !kinds.contains(&hit.kind) {
            kinds.push(hit.kind);
        }
    }
    kinds
        .into_iter()
        .map(|kind| Group {
            kind,
            hits: of_kind(shown, kind).take(per_kind).cloned().collect(),
            total: of_kind(all, kind).count(),
            approximate: true,
        })
        .collect()
}

fn facets_of(hits: &[Hit], now: i64) -> Facets {
    let mut kinds: Vec<KindCount> = Kind::ALL
        .into_iter()
        .map(|kind| KindCount {
            kind,
            count: of_kind(hits, kind).count(),
        })
        .filter(|entry| entry.count > 0)
        .collect();
    kinds.sort_by_key(|entry| (Reverse(entry.count), entry.kind));
    let dates = SPANS.into_iter().map(|(label, span)| DateCount {
        label: label.to_owned(),
        count: hits.iter().filter(|h| now - h.modified_at <= span).count(),
    });
    Facets {
        kinds,
        people: people_of(hits),
        dates: dates.filter(|entry| entry.count > 0).collect(),
    }
}

fn people_of(hits: &[Hit]) -> Vec<PersonCount> {
    let mut counted: HashMap<i64, PersonCount> = HashMap::new();
    for hit in hits {
        if let (Some(id), Some(name)) = (hit.author_id, &hit.author_name) {
            let entry = counted.entry(id).or_insert_with(|| PersonCount {
                id,
                name: name.clone(),
                count: 0,
            });
            entry.count += 1;
        }
    }
    let mut people: Vec<PersonCount> = counted.into_values().collect();
    people.sort_by_key(|entry| (Reverse(entry.count), entry.id));
    people.truncate(MAX_PEOPLE);
    people
}
