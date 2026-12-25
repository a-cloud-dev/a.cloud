use std::collections::HashMap;

use sqlx::PgConnection;

use super::paging::{Light, PageQuery, Plan, filtered, plan};
use super::rows::ChildRow;
use super::{Entry, Files, mounts};
use crate::secret::unix_now;
use crate::{Error, Result};

const MAX_SELECTION: usize = super::paging::MAX_SELECTION;

#[derive(Debug)]
pub struct Window {
    pub entries: Vec<Entry>,
    pub total: i64,
    pub folders: i64,
    pub next: Option<String>,
}

fn light_of(entry: &Entry) -> Light {
    Light {
        id: entry.node.id,
        name: entry.name.clone(),
        is_dir: entry.node.is_dir,
        size: entry.node.size,
        mime: entry.node.mime.clone(),
        mtime: entry.node.mtime,
        owner_id: entry.node.owner_id,
        owner_name: entry.owner_name.clone(),
    }
}

pub fn window_of_entries(entries: Vec<Entry>, query: &PageQuery) -> Result<Window> {
    let lights: Vec<Light> = entries.iter().map(light_of).collect();
    let planned = plan(lights, query, unix_now())?;

    Ok(assemble(
        planned,
        entries
            .into_iter()
            .map(|entry| (entry.node.id, entry))
            .collect(),
    ))
}

fn assemble(planned: Plan, mut by_id: HashMap<i64, Entry>) -> Window {
    Window {
        entries: planned
            .ids
            .iter()
            .filter_map(|id| by_id.remove(id))
            .collect(),
        total: planned.total,
        folders: planned.folders,
        next: planned.next,
    }
}

async fn index(
    conn: &mut PgConnection,
    user_id: i64,
    folder: &Entry,
) -> Result<(Vec<Light>, HashMap<i64, Entry>)> {
    let node_id = folder.node.id;
    let mut items: Vec<Light> = sqlx::query_as(super::sql::CHILDREN_LIGHT.as_str())
        .bind(user_id)
        .bind(unix_now())
        .bind(node_id)
        .fetch_all(&mut *conn)
        .await?;
    let mut mounted = HashMap::new();
    if folder.node.parent_id.is_none() && folder.node.owner_id == user_id {
        let taken: std::collections::HashSet<String> =
            items.iter().map(|item| item.name.clone()).collect();
        let found = mounts::named(mounts::load_raw(conn, user_id).await?, &taken);
        for entry in found {
            items.push(light_of(&entry));
            mounted.insert(entry.node.id, entry);
        }
    }

    Ok((items, mounted))
}

async fn full_entries(
    conn: &mut PgConnection,
    user_id: i64,
    node_id: i64,
    ids: &[i64],
) -> Result<HashMap<i64, Entry>> {
    let rows: Vec<ChildRow> = sqlx::query_as(super::sql::CHILDREN_BY_IDS.as_str())
        .bind(user_id)
        .bind(unix_now())
        .bind(node_id)
        .bind(ids)
        .fetch_all(&mut *conn)
        .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let entry = row.row.into_entry();
            (entry.node.id, entry)
        })
        .collect())
}

impl Files {
    pub async fn children_window(
        &self,
        user_id: i64,
        node_id: i64,
        query: &PageQuery,
    ) -> Result<Window> {
        let folder = self.find(user_id, node_id).await?;

        self.children_window_of(user_id, &folder, query).await
    }

    pub async fn children_window_of(
        &self,
        user_id: i64,
        folder: &Entry,
        query: &PageQuery,
    ) -> Result<Window> {
        let node_id = folder.node.id;
        let mut conn = self.db.acquire().await?;
        let (items, mounted) = index(&mut conn, user_id, folder).await?;
        let planned = plan(items, query, unix_now())?;
        let wanted: Vec<i64> = planned
            .ids
            .iter()
            .copied()
            .filter(|id| !mounted.contains_key(id))
            .collect();
        let mut by_id = full_entries(&mut conn, user_id, node_id, &wanted).await?;
        drop(conn);
        by_id.extend(mounted);

        let mut window = assemble(planned, by_id);
        window.entries = self.lensed(user_id, window.entries).await?;
        Ok(window)
    }

    pub async fn select_children(
        &self,
        user_id: i64,
        node_id: i64,
        query: &PageQuery,
    ) -> Result<Vec<i64>> {
        let folder = self.find(user_id, node_id).await?;
        let mut conn = self.db.acquire().await?;
        let (items, _) = index(&mut conn, user_id, &folder).await?;
        let kept = filtered(items, query, unix_now())?;
        if kept.len() > MAX_SELECTION {
            return Err(Error::invalid(
                "query",
                "too many entries to select at once",
            ));
        }

        Ok(kept.into_iter().map(|item| item.id).collect())
    }
}
