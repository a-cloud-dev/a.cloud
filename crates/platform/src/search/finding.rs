use acloud_search::matching;
use serde_json::Value;
use sqlx::PgPool;

use crate::SearchIndex;
use crate::notifications::subjects;
use crate::search::indexing::MICROS;
use acloud_core::sources::apps::{readable_of, subject_pairs, visible_entries};
use acloud_rights::identity::require_user;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

const FIND: &str = include_str!("../../sql/find_entries.sql");
const MAX_QUERY_CHARS: usize = 200;
const MAX_HITS: usize = 50;
const UNSEEN_ROOM: usize = 50;
const MAX_BATCHES: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundEntry {
    pub id: String,
    pub about: Vec<(String, String)>,
    pub title: String,
    pub snippet: String,
    pub path: String,
    pub changed_at: i64,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    entry_id: String,
    about: Value,
    title: String,
    path: String,
    modified_at: i64,
    snippet: String,
}

impl From<Row> for FoundEntry {
    fn from(row: Row) -> Self {
        let in_app = row.path.splitn(4, '/').nth(3).unwrap_or_default();
        Self {
            id: row.entry_id,
            about: subject_pairs(&row.about),
            title: row.title,
            snippet: row.snippet,
            path: format!("/{in_app}"),
            changed_at: row.modified_at.saturating_mul(MICROS),
        }
    }
}

fn unavailable<E>(_: E) -> CapabilityError {
    CapabilityError::Unavailable
}

struct Sought<'a> {
    by: &'a Invocation,
    user: i64,
    query: String,
    prefix: String,
    readable: Vec<i64>,
    about: Option<Value>,
    batch: usize,
}

impl Sought<'_> {
    async fn rows(&self, db: &PgPool, passed: usize) -> CapabilityResult<Vec<Row>> {
        let count = |number: usize| i64::try_from(number).unwrap_or(i64::MAX);
        Ok(sqlx::query_as(FIND)
            .bind(&self.by.tenant)
            .bind(&self.by.plugin)
            .bind(&self.readable)
            .bind(&self.query)
            .bind(&self.prefix)
            .bind(&self.about)
            .bind(count(self.batch))
            .bind(count(passed))
            .fetch_all(db)
            .await?)
    }

    async fn hits(&self, db: &PgPool, limit: usize) -> CapabilityResult<Vec<FoundEntry>> {
        let mut hits: Vec<FoundEntry> = Vec::new();
        for turn in 0..MAX_BATCHES {
            let rows = self.rows(db, turn * self.batch).await?;
            let numbers: Vec<i64> = rows.iter().map(|row| row.id).collect();
            let seen = visible_entries(&mut *db.acquire().await?, self.user, &numbers)
                .await
                .map_err(unavailable)?;
            let is_last = rows.len() < self.batch;
            let shown = rows.into_iter().filter(|row| seen.contains(&row.id));
            let room = limit - hits.len();
            hits.extend(shown.take(room).map(FoundEntry::from));
            if is_last || hits.len() == limit {
                break;
            }
        }
        Ok(hits)
    }
}

impl SearchIndex {
    pub(crate) async fn find(
        &self,
        by: &Invocation,
        query: &str,
        about: Option<(String, String)>,
        limit: usize,
    ) -> CapabilityResult<Vec<FoundEntry>> {
        let user = require_user(&mut *self.db.acquire().await?, by).await?;
        let query: String = query.chars().take(MAX_QUERY_CHARS).collect();
        let prefix = matching(&query);
        if prefix.is_empty() {
            return Ok(Vec::new());
        }
        let limit = limit.clamp(1, MAX_HITS);
        let app = (by.tenant.as_str(), by.plugin.as_str());
        let readable = readable_of(&mut *self.db.acquire().await?, user, Some(app))
            .await
            .map_err(unavailable)?;
        let sought = Sought {
            by,
            user,
            query,
            prefix,
            readable,
            about: about.map(|one| subjects(&[one])),
            batch: limit + UNSEEN_ROOM,
        };
        sought.hits(&self.db, limit).await
    }
}
