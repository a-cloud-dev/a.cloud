use acloud_core::sources::apps::visible_entries;
use acloud_core::sources::newest::{Asked, Newest, Position};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};
use acloud_search::Wording;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use crate::FoundEntry;
use crate::notifications::subjects;
use crate::search::finding::{Finding, Row, shortened, unavailable};

const SHOWN: &str = include_str!("../../sql/shown_entries.sql");
const MAX_HITS: usize = 100;
const MAX_STEPS: usize = 5;
const PURPOSE: &str = "newest entries";

pub struct FoundPage {
    pub hits: Vec<FoundEntry>,
    pub next: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Next {
    of: String,
    changed_at: i64,
    id: i64,
}

fn question(
    by: &Invocation,
    user: i64,
    query: &str,
    about: Option<&(String, String)>,
) -> CapabilityResult<String> {
    let whole = (PURPOSE, &by.tenant, &by.plugin, user, query, about);
    let whole = serde_json::to_vec(&whole).map_err(unavailable)?;
    Ok(blake3::hash(&whole).to_hex().to_string())
}

fn foreign<E>(_: E) -> CapabilityError {
    CapabilityError::Invalid("`after` is not the `next` of a page of this search".into())
}

async fn walk(
    db: &mut PgConnection,
    asked: Asked,
    mut after: Position,
    limit: usize,
) -> CapabilityResult<(Vec<i64>, Option<Position>)> {
    let user = asked.user;
    let newest = Newest::open(&mut *db, asked).await.map_err(unavailable)?;
    let mut found = Vec::new();
    for _ in 0..MAX_STEPS {
        let step = newest
            .step(&mut *db, after, limit - found.len())
            .await
            .map_err(unavailable)?;
        let ids: Vec<i64> = step.hits.iter().map(|hit| hit.id).collect();
        let seen = visible_entries(&mut *db, user, &ids)
            .await
            .map_err(unavailable)?;
        found.extend(ids.into_iter().filter(|id| seen.contains(id)));
        let Some(reached) = step.goes_on_after else {
            return Ok((found, None));
        };
        after = reached;
        if found.len() == limit {
            break;
        }
    }
    Ok((found, Some(after)))
}

impl Finding {
    pub(crate) async fn newest(
        &self,
        by: &Invocation,
        query: &str,
        about: Option<(String, String)>,
        after: Option<&str>,
        limit: usize,
    ) -> CapabilityResult<FoundPage> {
        let user = self.rights.person(by).await?;
        let query = shortened(query);
        let of = question(by, user, &query, about.as_ref())?;
        let after = match after {
            Some(sealed) => self.opened(sealed, &of)?,
            None => Position::START,
        };
        let wording = Wording::of(&query);
        if acloud_search::matching(&wording.names).is_empty() {
            return Ok(FoundPage {
                hits: Vec::new(),
                next: None,
            });
        }
        let text = wording.text.clone();
        let asked = Asked {
            user,
            tenant: by.tenant.clone(),
            plugin: by.plugin.clone(),
            wording,
            about: about.map(|one| subjects(&[one])),
        };
        let mut db = self.db.acquire().await?;
        let (found, next) = walk(&mut db, asked, after, limit.clamp(1, MAX_HITS)).await?;
        let rows: Vec<Row> = sqlx::query_as(SHOWN)
            .bind(found)
            .bind(text)
            .fetch_all(&mut *db)
            .await?;
        Ok(FoundPage {
            hits: rows.into_iter().map(FoundEntry::from).collect(),
            next: next.map(|reached| self.sealed(of, reached)).transpose()?,
        })
    }

    fn sealed(&self, of: String, reached: Position) -> CapabilityResult<String> {
        let Position { changed_at, id } = reached;
        let next = Next { of, changed_at, id };
        self.vault
            .seal(&serde_json::to_string(&next).map_err(unavailable)?)
    }

    fn opened(&self, sealed: &str, of: &str) -> CapabilityResult<Position> {
        let opened = self.vault.open(sealed).map_err(foreign)?;
        let next: Next = serde_json::from_str(&opened).map_err(foreign)?;
        if next.of != of {
            return Err(foreign(()));
        }
        Ok(Position {
            changed_at: next.changed_at,
            id: next.id,
        })
    }
}
