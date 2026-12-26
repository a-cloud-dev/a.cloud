use std::collections::HashSet;

use acloud_base::{Ctx, Result};
use acloud_search::{Kind, Ref, Source, document};
use async_trait::async_trait;
use sqlx::PgConnection;

use crate::capabilities::{readable_entries, visible_entries};

pub(super) struct AppSource;

#[async_trait]
impl Source for AppSource {
    fn kind(&self) -> Kind {
        Kind::Plugin
    }

    async fn places(&self, c: &mut PgConnection, ctx: &Ctx<'_>) -> Result<Vec<i64>> {
        if ctx.actor.token().is_some() {
            return Ok(Vec::new());
        }
        let entries = readable_entries(c, ctx.require_person()?).await?;
        let place = |id| {
            document(Ref {
                kind: Kind::Plugin,
                id,
            })
        };
        Ok(entries.into_iter().map(place).collect())
    }

    async fn visible(
        &self,
        c: &mut PgConnection,
        ctx: &Ctx<'_>,
        ids: &[i64],
    ) -> Result<HashSet<i64>> {
        if ctx.actor.token().is_some() {
            return Ok(HashSet::new());
        }
        visible_entries(c, ctx.require_person()?, ids).await
    }
}
