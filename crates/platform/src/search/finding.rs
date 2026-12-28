use acloud_search::{Wording, matching};
use serde_json::Value;
use sqlx::PgPool;

use crate::notifications::subjects;
use crate::secrets::Vault;
use acloud_core::sources::apps::{readable_of, subject_pairs, visible_entries};
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Result as CapabilityResult, Rights,
};

const FIND: &str = include_str!("../../sql/find_entries.sql");
pub(super) const MAX_QUERY_CHARS: usize = 200;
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
pub(super) struct Row {
    id: i64,
    entry_id: String,
    about: Value,
    title: String,
    path: String,
    changed_at: i64,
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
            changed_at: row.changed_at,
        }
    }
}

pub(super) fn unavailable<E>(_: E) -> CapabilityError {
    CapabilityError::Unavailable
}

pub(super) fn shortened(query: &str) -> String {
    query.chars().take(MAX_QUERY_CHARS).collect()
}

struct Sought<'a> {
    by: &'a Invocation,
    user: i64,
    wording: Wording,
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
            .bind(&self.wording.text)
            .bind(&self.prefix)
            .bind(&self.about)
            .bind(count(self.batch))
            .bind(count(passed))
            .bind(&self.wording.phrases)
            .bind(&self.wording.unwanted)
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

#[derive(Clone)]
pub struct Finding {
    pub(super) db: PgPool,
    pub(super) rights: Rights,
    pub(super) vault: Vault,
}

impl Finding {
    pub(crate) fn new(rights: Rights, vault: Vault) -> Self {
        Self {
            db: rights.db().clone(),
            rights,
            vault,
        }
    }

    pub(crate) async fn find(
        &self,
        by: &Invocation,
        query: &str,
        about: Option<(String, String)>,
        limit: usize,
    ) -> CapabilityResult<Vec<FoundEntry>> {
        let user = self.rights.person(by).await?;
        let wording = Wording::of(&shortened(query));
        let prefix = matching(&wording.names);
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
            wording,
            prefix,
            readable,
            about: about.map(|one| subjects(&[one])),
            batch: limit + UNSEEN_ROOM,
        };
        sought.hits(&self.db, limit).await
    }
}
