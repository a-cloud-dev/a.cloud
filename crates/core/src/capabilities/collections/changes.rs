use super::content::cursor;
use super::read::{CollectionChanges, bad_token};
use super::{Capabilities, CapabilityResult, Held, Invocation, MAX_PAGE_BYTES, MAX_ROWS};

const CHANGES: &str = include_str!("../../../sql/port/changes.sql");

#[derive(sqlx::FromRow)]
struct ChangeRow {
    changed_uid: String,
    seq: i64,
    etag: Option<String>,
    data: Option<String>,
    found: i64,
}

impl Capabilities {
    pub async fn collection_changes(
        &self,
        invocation: &Invocation,
        collection: &str,
        since: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<CollectionChanges> {
        let actor = self.require_user(invocation).await?;
        let held = self.held_one(actor, collection).await?;
        match since {
            None => {
                self.first_changes(&held, 0, held.collection.sync_seq, limit)
                    .await
            }
            Some(token) => match token.strip_prefix('a') {
                Some(rest) => {
                    let (after, seq) = rest.split_once('.').ok_or_else(bad_token)?;
                    let (after, seq) = (cursor(Some(after))?, cursor(Some(seq))?);
                    self.first_changes(&held, after, seq, limit).await
                }
                None => self.later_changes(&held, cursor(Some(token))?, limit).await,
            },
        }
    }

    async fn first_changes(
        &self,
        held: &Held,
        after: i64,
        seq: i64,
        limit: u32,
    ) -> CapabilityResult<CollectionChanges> {
        let (objects, next) = self.page_of(held, after, limit).await?;
        Ok(CollectionChanges {
            changed: objects
                .into_iter()
                .filter_map(|object| held.shape(object))
                .collect(),
            removed: Vec::new(),
            token: next.map_or_else(|| seq.to_string(), |id| format!("a{id}.{seq}")),
            more: next.is_some(),
        })
    }

    async fn later_changes(
        &self,
        held: &Held,
        since: i64,
        limit: u32,
    ) -> CapabilityResult<CollectionChanges> {
        let collection = &held.collection;
        let is_pruned = since != 0 && since < collection.changes_floor;
        if since < 0 || since > collection.sync_seq || is_pruned {
            return Err(bad_token());
        }
        let limit = limit.clamp(1, MAX_ROWS);
        let rows: Vec<ChangeRow> = sqlx::query_as(CHANGES)
            .bind(collection.id)
            .bind(since)
            .bind(i64::from(limit))
            .bind(MAX_PAGE_BYTES)
            .fetch_all(&self.db)
            .await?;
        let found = rows.first().map_or(0, |row| row.found);
        let is_cut = i64::try_from(rows.len()).unwrap_or(i64::MAX) < found;
        let is_full = found >= i64::from(limit);
        let token = rows.last().map_or(since, |row| row.seq);
        let mut changes = CollectionChanges {
            token: token.to_string(),
            more: is_cut || is_full,
            ..CollectionChanges::default()
        };
        for row in rows {
            let shaped = row
                .etag
                .zip(row.data)
                .and_then(|(etag, data)| held.stored(row.changed_uid.clone(), etag, data));
            match shaped {
                Some(object) => changes.changed.push(object),
                None => changes.removed.push(row.changed_uid),
            }
        }
        changes.changed.dedup_by(|a, b| a.key == b.key);
        Ok(changes)
    }
}
