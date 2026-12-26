use std::collections::{HashMap, HashSet};

use acloud_base::Ctx;
use sqlx::PgConnection;

use crate::late::Late;
use crate::pick::Candidate;
use crate::{Hit, Kind, Sources, Spot};

pub struct Judge<'a> {
    pub c: &'a mut PgConnection,
    pub ctx: &'a Ctx<'a>,
    pub sources: &'a Sources,
    pub late: &'a mut Late,
}

impl Judge<'_> {
    pub async fn places(&mut self, kind: Kind) -> Option<Vec<i64>> {
        let source = self.sources.of(kind)?;
        match source.places(&mut *self.c, self.ctx).await {
            Ok(places) => Some(places),
            Err(error) => {
                self.late.failed(kind, "places", &error);
                None
            }
        }
    }

    pub async fn seen(&mut self, found: &[Candidate], by_text: bool) -> HashSet<(i16, i64)> {
        let mut seen = HashSet::new();
        for kind in Kind::ALL {
            let code = kind.code();
            let ids: HashSet<i64> = found
                .iter()
                .filter(|one| one.kind == code)
                .map(|one| one.ref_id)
                .collect();
            if ids.is_empty() {
                continue;
            }
            let ids: Vec<i64> = ids.into_iter().collect();
            let mut visible = self.visible(kind, &ids).await;
            if by_text && !visible.is_empty() {
                let ids: Vec<i64> = visible.iter().copied().collect();
                let sealed = self.sealed(kind, &ids).await;
                visible.retain(|id| !sealed.contains(id));
            }
            seen.extend(visible.into_iter().map(|id| (code, id)));
        }
        seen
    }

    pub async fn sealed(&mut self, kind: Kind, ids: &[i64]) -> HashSet<i64> {
        let all = || ids.iter().copied().collect();
        let Some(source) = self.sources.of(kind) else {
            return all();
        };
        match source.sealed(&mut *self.c, self.ctx, ids).await {
            Ok(sealed) => sealed,
            Err(error) => {
                self.late.failed(kind, "sealed", &error);
                all()
            }
        }
    }

    pub async fn visible(&mut self, kind: Kind, ids: &[i64]) -> HashSet<i64> {
        let Some(source) = self.sources.of(kind) else {
            return HashSet::new();
        };
        match source.visible(&mut *self.c, self.ctx, ids).await {
            Ok(visible) => visible,
            Err(error) => {
                self.late.failed(kind, "visible", &error);
                HashSet::new()
            }
        }
    }

    pub async fn spots(
        &mut self,
        kind: Kind,
        places: &[i64],
        ids: &[i64],
    ) -> Option<HashMap<i64, Spot>> {
        let source = self.sources.of(kind)?;
        match source.spots(&mut *self.c, self.ctx, places, ids).await {
            Ok(spots) => Some(spots),
            Err(error) => {
                self.late.failed(kind, "spots", &error);
                None
            }
        }
    }

    pub async fn named(&mut self, kind: Kind, words: &str) -> Vec<Hit> {
        let Some(source) = self.sources.of(kind) else {
            return Vec::new();
        };
        let named = match source.named(&mut *self.c, self.ctx, words).await {
            Ok(named) => named,
            Err(error) => {
                self.late.failed(kind, "named", &error);
                return Vec::new();
            }
        };
        if named.is_empty() {
            return named;
        }
        let ids: Vec<i64> = named.iter().map(|hit| hit.id).collect();
        let visible = self.visible(kind, &ids).await;
        named
            .into_iter()
            .filter(|hit| hit.kind == kind && visible.contains(&hit.id))
            .collect()
    }
}
