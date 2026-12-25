use std::collections::HashMap;

use acloud_base::{Ask, Ctx, Db, Error, From, Result};
use acloud_files::locks::{self, Lock};
use acloud_files::properties::{self, Property};
use acloud_files::{By, Counts, Crumb, Entry, Of, Usage, View, counts, list, paths, usage};
use sqlx::PgConnection;
use tokio::sync::mpsc::Sender;

const PAGE: u16 = 2000;

pub struct Wanted {
    pub has_children: bool,
    pub usage: bool,
    pub counts: bool,
    pub locks: bool,
    pub properties: bool,
}

pub struct Head {
    pub usage: Option<Usage>,
    pub counts: Option<Counts>,
}

#[derive(Default)]
pub struct Rows {
    pub entries: Vec<Entry>,
    pub locks: Vec<Lock>,
    pub lock_roots: HashMap<i64, Vec<Crumb>>,
    pub properties: HashMap<i64, Vec<Property>>,
}

pub async fn propfind(
    db: &Db,
    ctx: &Ctx<'_>,
    me: i64,
    path: &[String],
    wanted: &Wanted,
    client: &Sender<Rows>,
) -> Result<Head> {
    let mut c = db.connection().await?;
    let entry = list(
        &mut c,
        ctx,
        Of::Path(path),
        &View::default(),
        &Ask::first(1),
    )
    .await?
    .only()?;
    let (id, is_dir) = (entry.node.id, entry.node.is_dir);
    let head = Head {
        usage: match wanted.usage && is_dir {
            true => usage(&mut c, &[me]).await?.remove(&me),
            false => None,
        },
        counts: match wanted.counts && is_dir {
            true => counts(&mut c, ctx, &[id]).await?.remove(&id),
            false => None,
        },
    };
    let first = rows(&mut c, ctx, vec![entry], wanted).await?;
    drop(c);
    send(client, first).await?;
    if wanted.has_children && is_dir {
        children(db, ctx, id, wanted, client).await?;
    }
    Ok(head)
}

async fn children(
    db: &Db,
    ctx: &Ctx<'_>,
    folder: i64,
    wanted: &Wanted,
    client: &Sender<Rows>,
) -> Result<()> {
    let view = View {
        sort: Some(By::Id),
        ..View::default()
    };
    let mut ask = Ask::first(PAGE);
    loop {
        let mut c = db.connection().await?;
        let page = list(&mut c, ctx, Of::Folder(folder), &view, &ask).await?;
        let found = rows(&mut c, ctx, page.items, wanted).await?;
        drop(c);
        send(client, found).await?;
        let Some(next) = page.next else {
            return Ok(());
        };
        ask.from = From::After(next);
    }
}

async fn rows(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    entries: Vec<Entry>,
    wanted: &Wanted,
) -> Result<Rows> {
    let ids: Vec<i64> = entries.iter().map(|entry| entry.node.id).collect();
    let mut rows = Rows {
        entries,
        ..Rows::default()
    };
    if wanted.properties {
        rows.properties = properties::list(c, ctx, &ids).await?;
    }
    if wanted.locks {
        rows.locks = locks::list(c, ctx, &ids).await?;
    }
    if !rows.locks.is_empty() {
        let roots: Vec<i64> = rows.locks.iter().map(|lock| lock.node_id).collect();
        rows.lock_roots = paths(c, ctx, &roots).await?;
    }
    Ok(rows)
}

async fn send(client: &Sender<Rows>, rows: Rows) -> Result<()> {
    client.send(rows).await.map_err(|_| Error::WorkerStopped)
}
