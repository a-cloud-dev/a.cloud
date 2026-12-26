use std::collections::{HashMap, HashSet};

use acloud_base::Ctx;
use sqlx::PgConnection;

use crate::late::Late;
use crate::{Hit, Kind, Sources, Target};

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

    pub async fn targets(&mut self, kind: Kind, ids: &[i64]) -> Option<HashMap<i64, Target>> {
        let source = self.sources.of(kind)?;
        match source.targets(&mut *self.c, ids).await {
            Ok(targets) => Some(targets),
            Err(error) => {
                self.late.failed(kind, "targets", &error);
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
