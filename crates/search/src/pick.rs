use std::collections::HashSet;

use acloud_base::{Ctx, Result};
use sqlx::postgres::PgArguments;
use sqlx::query::QueryAs;
use sqlx::{FromRow, Postgres};
use tokio::time::{Instant, timeout_at};

use crate::Search;
use crate::late::Late;

const WIDER: usize = 10;
const ROUNDS: usize = 2;

#[derive(Clone, Debug, Default)]
pub struct Scope {
    pub places: Vec<i64>,
    pub kinds: Vec<i16>,
    pub authors: Option<Vec<i64>>,
    pub after: Option<i64>,
    pub before: Option<i64>,
    pub within: Option<String>,
    pub closed_kinds: Vec<i16>,
    pub closed_paths: Vec<String>,
    pub unwanted: Option<String>,
}

#[derive(Clone, Debug, FromRow)]
pub struct Candidate {
    pub doc_id: i64,
    pub kind: i16,
    pub ref_id: i64,
    pub chunk_id: Option<i64>,
}

pub struct Lane {
    pub name: &'static str,
    pub setup: Option<&'static str>,
    pub sql: String,
    pub limit: usize,
    pub is_by_text: bool,
    pub words: Vec<String>,
}

#[derive(Clone, Copy)]
pub struct Looking<'a> {
    pub ctx: &'a Ctx<'a>,
    pub scope: &'a Scope,
    pub until: Instant,
}

#[derive(Default)]
pub struct Picked {
    pub found: Vec<Candidate>,
    pub is_late: bool,
    pub late: Late,
}

type Asked<'q> = QueryAs<'q, Postgres, Candidate, PgArguments>;

impl Candidate {
    pub const fn named(&self) -> (i16, i64) {
        (self.kind, self.ref_id)
    }
}

impl Picked {
    pub fn late() -> Self {
        Self {
            is_late: true,
            ..Self::default()
        }
    }

    pub fn with(mut self, more: Self) -> Self {
        let known: HashSet<i64> = self.found.iter().map(|one| one.doc_id).collect();
        let is_new = |one: &Candidate| !known.contains(&one.doc_id);
        self.found.extend(more.found.into_iter().filter(is_new));
        self.is_late |= more.is_late;
        self.late.join(more.late);
        self
    }
}

impl Scope {
    pub const fn is_unfiltered(&self) -> bool {
        self.authors.is_none()
            && self.after.is_none()
            && self.before.is_none()
            && self.within.is_none()
    }

    fn asked<'q>(&'q self, lane: &'q Lane, limit: usize, passed: &'q [i64]) -> Asked<'q> {
        let asked = sqlx::query_as(&lane.sql)
            .bind(&self.places)
            .bind(i64::try_from(limit).unwrap_or(i64::MAX))
            .bind(&self.kinds)
            .bind(&self.authors)
            .bind(self.after)
            .bind(self.before)
            .bind(&self.within)
            .bind(&self.closed_kinds)
            .bind(&self.closed_paths)
            .bind(passed)
            .bind(&self.unwanted);
        lane.words
            .iter()
            .fold(asked, |asked, word| asked.bind(word))
    }
}

pub async fn within<T>(
    until: Instant,
    lane: &'static str,
    found: impl Future<Output = Result<T>>,
) -> Option<T> {
    match timeout_at(until, found).await {
        Ok(Ok(found)) => Some(found),
        Ok(Err(error)) => {
            tracing::warn!(lane, %error, "a part of the search failed");
            None
        }
        Err(_) => None,
    }
}

impl Search {
    pub(crate) async fn pick(&self, looking: &Looking<'_>, lane: &Lane) -> Picked {
        let mut picked = Picked::default();
        let mut passed: Vec<i64> = Vec::new();
        let mut limit = lane.limit;
        for _ in 0..ROUNDS {
            let judged = async {
                let page = self.page(looking, lane, limit, &passed).await?;
                let seen = self
                    .seen(looking.ctx, lane, &page, &mut picked.late)
                    .await?;
                Ok((page, seen))
            };
            let Some((page, seen)) = within(looking.until, lane.name, judged).await else {
                picked.is_late = true;
                return picked;
            };
            let is_last = page.len() < limit;
            passed.extend(page.iter().map(|one| one.doc_id));
            let visible = page.into_iter().filter(|one| seen.contains(&one.named()));
            picked.found.extend(visible);
            if is_last || picked.found.len() >= lane.limit {
                break;
            }
            limit = limit.saturating_mul(WIDER);
        }
        picked.found.truncate(lane.limit);
        picked
    }

    async fn page(
        &self,
        looking: &Looking<'_>,
        lane: &Lane,
        limit: usize,
        passed: &[i64],
    ) -> Result<Vec<Candidate>> {
        let asked = looking.scope.asked(lane, limit, passed);
        let Some(setup) = lane.setup else {
            return Ok(asked.fetch_all(&mut *self.db.connection().await?).await?);
        };
        let mut tx = self.db.begin();
        let c = tx.conn().await?;
        sqlx::query(setup).execute(&mut *c).await?;
        let found = asked.fetch_all(c).await?;
        tx.commit().await?;
        Ok(found)
    }

    async fn seen(
        &self,
        ctx: &Ctx<'_>,
        lane: &Lane,
        page: &[Candidate],
        late: &mut Late,
    ) -> Result<HashSet<(i16, i64)>> {
        let mut c = self.db.connection().await?;
        Ok(self
            .judge(&mut c, ctx, late)
            .seen(page, lane.is_by_text)
            .await)
    }
}
