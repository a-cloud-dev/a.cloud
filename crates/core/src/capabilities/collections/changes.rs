use super::content::{Window, cursor};
use super::read::{CollectionChanges, bad_token};
use super::{Capabilities, CapabilityResult, Held, Invocation, MAX_PAGE_BYTES, MAX_ROWS};
use crate::collections::Object;

const CHANGES: &str = include_str!("../../../sql/port/changes.sql");

#[derive(sqlx::FromRow)]
struct ChangeRow {
    changed_uid: String,
    seq: i64,
    etag: Option<String>,
    component: Option<String>,
    data: Option<String>,
    class: Option<String>,
    size: i64,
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
        let window = Window {
            ids: vec![held.collection.id],
            after,
            range: None,
            limit,
        };
        let (objects, next) = self.page_of(window).await?;
        let mut changes = CollectionChanges {
            token: next.map_or_else(|| seq.to_string(), |id| format!("a{id}.{seq}")),
            more: next.is_some(),
            ..CollectionChanges::default()
        };
        for object in objects {
            changes.changed.extend(held.shape(object)?);
        }
        Ok(changes)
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
            changed_row(held, row, &mut changes)?;
        }
        changes.changed.dedup_by(|a, b| a.key == b.key);
        Ok(changes)
    }
}

fn changed_row(
    held: &Held,
    row: ChangeRow,
    changes: &mut CollectionChanges,
) -> CapabilityResult<()> {
    let uid = row.changed_uid;
    let (Some(etag), Some(component), Some(data), Some(class)) =
        (row.etag, row.component, row.data, row.class)
    else {
        changes.removed.push(uid);
        return Ok(());
    };
    let object = Object {
        id: 0,
        collection_id: held.collection.id,
        uri: String::new(),
        uid: uid.clone(),
        etag,
        data,
        size: i32::try_from(row.size).unwrap_or(i32::MAX),
        component,
        first_start: None,
        last_end: None,
        is_recurring: false,
        class,
        created_at: 0,
        modified_at: 0,
    };
    match held.shape(object)? {
        Some(shaped) => changes.changed.push(shaped),
        None => changes.removed.push(uid),
    }
    Ok(())
}
