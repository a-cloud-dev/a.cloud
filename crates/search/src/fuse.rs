use std::collections::{HashMap, HashSet};

use crate::lanes::Candidate;

const RRF_K: f64 = 60.0;
pub const TITLE_WEIGHT: f64 = 1.5;
pub const WORD_WEIGHT: f64 = 1.0;
pub const VECTOR_WEIGHT: f64 = 1.0;

#[derive(Clone, Debug)]
pub struct Fused {
    pub doc_id: i64,
    pub kind: i16,
    pub ref_id: i64,
    pub chunk_id: Option<i64>,
    pub score: f64,
}

pub fn fuse(lanes: &[(f64, &[Candidate])]) -> Vec<Fused> {
    let mut by_doc: HashMap<i64, Fused> = HashMap::new();
    for (weight, lane) in lanes {
        let mut seen = HashSet::new();
        let mut rank = 0.0;
        for candidate in lane.iter().filter(|c| seen.insert(c.doc_id)) {
            rank += 1.0;
            let entry = by_doc.entry(candidate.doc_id).or_insert(Fused {
                doc_id: candidate.doc_id,
                kind: candidate.kind,
                ref_id: candidate.ref_id,
                chunk_id: None,
                score: 0.0,
            });
            entry.score += weight / (RRF_K + rank);
            if entry.chunk_id.is_none() {
                entry.chunk_id = candidate.chunk_id;
            }
        }
    }
    let mut fused: Vec<Fused> = by_doc.into_values().collect();
    fused.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.doc_id.cmp(&b.doc_id))
    });
    fused
}
