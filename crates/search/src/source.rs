use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use acloud_base::{Ctx, Result};
use async_trait::async_trait;
use sqlx::PgConnection;

use crate::{Doc, Hit, Kind, Spot};

#[async_trait]
pub trait Source: Send + Sync {
    fn kind(&self) -> Kind;

    fn is_walked(&self) -> bool {
        false
    }

    async fn places(&self, c: &mut PgConnection, ctx: &Ctx<'_>) -> Result<Vec<i64>>;

    async fn visible(
        &self,
        c: &mut PgConnection,
        ctx: &Ctx<'_>,
        ids: &[i64],
    ) -> Result<HashSet<i64>>;

    async fn sealed(
        &self,
        _c: &mut PgConnection,
        _ctx: &Ctx<'_>,
        _ids: &[i64],
    ) -> Result<HashSet<i64>> {
        Ok(HashSet::new())
    }

    async fn spots(
        &self,
        _c: &mut PgConnection,
        _ctx: &Ctx<'_>,
        _places: &[i64],
        _ids: &[i64],
    ) -> Result<HashMap<i64, Spot>> {
        Ok(HashMap::new())
    }

    async fn named(&self, _c: &mut PgConnection, _ctx: &Ctx<'_>, _words: &str) -> Result<Vec<Hit>> {
        Ok(Vec::new())
    }

    async fn docs(&self, _c: &mut PgConnection, _ids: &[i64]) -> Result<Vec<Doc>> {
        Ok(Vec::new())
    }

    async fn below(&self, _c: &mut PgConnection, _id: i64) -> Result<Vec<i64>> {
        Ok(Vec::new())
    }

    async fn text(&self, _id: i64, _key: &str) -> Result<Option<String>> {
        Ok(None)
    }

    async fn count(&self, _c: &mut PgConnection) -> Result<i64> {
        Ok(0)
    }

    async fn after(&self, _c: &mut PgConnection, _last: i64, _limit: u16) -> Result<Vec<i64>> {
        Ok(Vec::new())
    }
}

#[derive(Clone)]
pub struct Sources(Arc<[Arc<dyn Source>]>);

impl Sources {
    pub fn new(sources: Vec<Arc<dyn Source>>) -> Self {
        Self(sources.into())
    }

    pub(crate) fn walked(&self) -> Vec<&dyn Source> {
        let all = self.0.iter().map(AsRef::as_ref);
        all.filter(|source: &&dyn Source| source.is_walked())
            .collect()
    }

    pub fn of(&self, kind: Kind) -> Option<&dyn Source> {
        self.0
            .iter()
            .map(AsRef::as_ref)
            .find(|source| source.kind() == kind)
    }
}
