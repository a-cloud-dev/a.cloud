use serde_json::Value;

use super::indexing::{MICROS, readable_of, subject_pairs, visible_entries};
use super::notices::subjects;
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::search::prefix_query;

const FIND: &str = include_str!("../../sql/plugins/find_entries.sql");
const MAX_QUERY_CHARS: usize = 200;
const MAX_HITS: usize = 50;
const UNSEEN_ROOM: usize = 50;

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

impl Capabilities {
    pub async fn find_entries(
        &self,
        invocation: &Invocation,
        query: &str,
        about: Option<(String, String)>,
        limit: usize,
    ) -> CapabilityResult<Vec<FoundEntry>> {
        let user = self.require_user(invocation).await?;
        let query: String = query.chars().take(MAX_QUERY_CHARS).collect();
        let prefix = prefix_query(&query);
        if prefix.is_empty() {
            return Ok(Vec::new());
        }
        let limit = limit.clamp(1, MAX_HITS);
        let app = (invocation.tenant.as_str(), invocation.plugin.as_str());
        let readable = readable_of(&self.db, user, Some(app))
            .await
            .map_err(unavailable)?;
        let about = about.map(|one| subjects(&[one]));
        let rows: Vec<Row> = sqlx::query_as(FIND)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(readable)
            .bind(&query)
            .bind(prefix)
            .bind(about)
            .bind(i64::try_from(limit + UNSEEN_ROOM).unwrap_or(i64::MAX))
            .fetch_all(&self.db)
            .await?;
        let numbers: Vec<i64> = rows.iter().map(|row| row.id).collect();
        let seen = visible_entries(&self.db, user, &numbers)
            .await
            .map_err(unavailable)?;
        Ok(rows
            .into_iter()
            .filter(|row| seen.contains(&row.id))
            .take(limit)
            .map(FoundEntry::from)
            .collect())
    }
}
