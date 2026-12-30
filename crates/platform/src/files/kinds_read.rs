use crate::files::kinds::{self, Reading, ReadingState, holder_of, person_of};
use crate::files::{Drive, FilePage, PluginEntry, node_of};
use crate::{CallBlobs, PluginBlob};
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Principal, Result as CapabilityResult,
};

const MAX_PAGE: u32 = 500;
const MAX_ASKED: usize = 500;
const READERS: &str = "SELECT g.person_id, g.kinds, g.with_shared, g.given_at
    FROM plugin_kind_grants g JOIN users u ON u.id = g.person_id AND NOT u.is_disabled
    WHERE g.tenant = $1 AND g.plugin_id = $2 AND g.given_at IS NOT NULL AND g.person_id > $3
      AND g.kinds && (SELECT kinds_permitted_to($2))
    ORDER BY g.person_id LIMIT $4";
const ASCENDING: &str = include_str!("../../sql/files_of_kind.sql");
const DESCENDING: &str = include_str!("../../sql/files_of_kind_newest.sql");

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Reader {
    pub person_id: i64,
    pub kinds: Vec<String>,
    pub with_shared: bool,
    pub given_at: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct Asking<'a> {
    pub kind: &'a str,
    pub after: Option<&'a str>,
    pub limit: u32,
    pub is_newest_first: bool,
}

impl Drive {
    pub async fn still(
        &self,
        by: &Invocation,
        person: Option<&str>,
        ids: &[String],
    ) -> CapabilityResult<Vec<String>> {
        let person = holder_of(by, person)?;
        if ids.len() > MAX_ASKED {
            let limit = format!("at most {MAX_ASKED} files at once");
            return Err(CapabilityError::Invalid(limit));
        }
        let nodes = ids.iter().map(|id| node_of(id));
        let nodes: Vec<i64> = nodes.collect::<CapabilityResult<_>>()?;
        let mut found = self.access.still_read(by, person, &nodes).await?;
        let kept = nodes.into_iter().filter(|node| found.remove(node));
        Ok(kept.map(|node| node.to_string()).collect())
    }

    pub async fn reading(
        &self,
        by: &Invocation,
        person: Option<&str>,
    ) -> CapabilityResult<Reading> {
        let person = person_of(by, person)?;
        let mut c = self.access.db.acquire().await?;
        kinds::reading(&mut c, (&by.tenant, &by.plugin), person).await
    }

    pub async fn readers(
        &self,
        by: &Invocation,
        after: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<(Vec<Reader>, Option<String>)> {
        if !matches!(by.principal, Principal::Service(_)) {
            return Err(CapabilityError::Denied);
        }
        let after = after.map(node_of).transpose()?.unwrap_or_default();
        let limit = limit.clamp(1, MAX_PAGE);
        let mut found: Vec<Reader> = sqlx::query_as(READERS)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(after)
            .bind(i64::from(limit) + 1)
            .fetch_all(&self.access.db)
            .await?;
        let is_more = found.len() > limit as usize;
        found.truncate(limit as usize);
        let last = found.last().filter(|_| is_more);
        let next = last.map(|reader| reader.person_id.to_string());
        Ok((found, next))
    }

    pub async fn mine(
        &self,
        by: &Invocation,
        person: Option<&str>,
        asking: Asking<'_>,
    ) -> CapabilityResult<FilePage> {
        let person = person_of(by, person)?;
        let reading = self.reading(by, Some(&person.to_string())).await?;
        if reading.state != ReadingState::Given {
            return Err(CapabilityError::Denied);
        }
        if !reading.kinds.iter().any(|kind| kind == asking.kind) {
            return Err(CapabilityError::Denied);
        }
        let limit = asking.limit.clamp(1, MAX_PAGE) as usize;
        let after = asking.after.map(node_of).transpose()?;
        let (query, start) = if asking.is_newest_first {
            (DESCENDING, i64::MAX)
        } else {
            (ASCENDING, 0)
        };
        let mut after = after.unwrap_or(start);
        let mut entries: Vec<PluginEntry> = Vec::new();
        loop {
            let nodes: Vec<i64> = sqlx::query_scalar(query)
                .bind(person)
                .bind(after)
                .bind([asking.kind])
                .bind(reading.with_shared)
                .bind(i64::try_from(limit + 1).unwrap_or(i64::MAX))
                .bind(acloud_base::secret::unix_now())
                .fetch_all(&self.access.db)
                .await?;
            let holder = (by.tenant.as_str(), by.plugin.as_str());
            let mut seen = self.access.access_by_kind(holder, person, &nodes).await?;
            for access in nodes.iter().filter_map(|node| seen.remove(node)) {
                if entries.len() == limit {
                    let next = entries.last().map(|last| last.id.to_string());
                    return Ok(FilePage { entries, next });
                }
                entries.push(PluginEntry::shown(&access.entry, false));
            }
            match nodes.last() {
                Some(&last) if nodes.len() > limit => after = last,
                _ => {
                    return Ok(FilePage {
                        entries,
                        next: None,
                    });
                }
            }
        }
    }

    pub async fn open_for(
        &self,
        by: &Invocation,
        person: &str,
        id: &str,
        call: &mut CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        let person = person_of(by, Some(person))?;
        let node = node_of(id)?;
        let holder = (by.tenant.as_str(), by.plugin.as_str());
        let mut found = self.access.access_by_kind(holder, person, &[node]).await?;
        let access = found.remove(&node).ok_or(CapabilityError::NotFound)?;
        self.lend(by, access, call).await
    }
}
