use std::collections::{HashMap, HashSet};

use acloud_base::{Ctx, Db, Lens, only};
use acloud_files::blobs::Blobs;
use acloud_files::{Crumb, Permissions, Which, find, paths};
use acloud_search::{Body, Doc, Kind, Place, Ref, Source, Spot, Target, locate};
use async_trait::async_trait;
use sqlx::{FromRow, PgConnection};

use super::words::Readers;
use crate::Result;
use crate::agents::{inside, roots};
use crate::secret::unix_now;

const MAX_DOCUMENT_BYTES: i64 = 64 * 1024 * 1024;
const SHARED: &str = "SELECT s.node_id FROM shares s
    WHERE (s.user_id = $1 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1))
      AND (s.expires_at IS NULL OR s.expires_at > $2)";
const VISIBLE: &str = "WITH asked AS MATERIALIZED (
        SELECT id, parent_id, owner_id FROM nodes
        WHERE id = ANY($2) AND parent_id IS NOT NULL AND trashed_at IS NULL),
    reachable AS MATERIALIZED (
        SELECT parent_id FROM (SELECT DISTINCT parent_id FROM asked) folder
        WHERE node_is_reachable(parent_id))
    SELECT asked.id FROM asked JOIN reachable USING (parent_id)
    WHERE (asked.owner_id = $1 OR share_bits($1, asked.id, $3) > 0)
      AND NOT ((SELECT receives_files($1)) AND waits_for($1, asked.id))";
const NODE: &str = "SELECT owner_id, name, is_dir, mime, blob, mtime, size
    FROM nodes WHERE id = $1 AND parent_id IS NOT NULL AND node_is_reachable(id)";
const ANCESTRY: &str = "WITH RECURSIVE up AS (
        SELECT id, name, parent_id, 0 AS depth FROM nodes WHERE id = $1
        UNION ALL
        SELECT n.id, n.name, n.parent_id, up.depth + 1 FROM nodes n
        JOIN up ON n.id = up.parent_id WHERE up.depth < 100
    ) SELECT id, name, parent_id FROM up ORDER BY depth";
const BELOW: &str = "WITH RECURSIVE d AS (
        SELECT id FROM nodes WHERE parent_id = $1
        UNION ALL
        SELECT n.id FROM nodes n JOIN d ON n.parent_id = d.id
    ) SELECT id FROM d";
const COUNT: &str = "SELECT count(*) FROM nodes WHERE parent_id IS NOT NULL";
const AFTER: &str =
    "SELECT id FROM nodes WHERE id > $1 AND parent_id IS NOT NULL ORDER BY id LIMIT $2";
const NAMED_AS: &str = "SELECT name, mime FROM nodes WHERE id = $1";

#[derive(FromRow)]
struct NodeRow {
    owner_id: i64,
    name: String,
    is_dir: bool,
    mime: String,
    blob: Option<String>,
    mtime: i64,
    size: i64,
}

#[derive(FromRow)]
struct Ancestor {
    id: i64,
    name: String,
    parent_id: Option<i64>,
}

impl NodeRow {
    fn body(&self, readers: &Readers) -> Body {
        let is_read = !self.is_dir
            && self.size <= MAX_DOCUMENT_BYTES
            && readers.of(&self.name, &self.mime).is_some();
        match &self.blob {
            Some(blob) if is_read => Body::Later { key: blob.clone() },
            _ => Body::Unchanged,
        }
    }

    fn into_doc(self, id: i64, up: &[Ancestor], readers: &Readers) -> Doc {
        let nodes = up.iter().map(|one| locate(Place::Node, one.id));
        let home = locate(Place::Home, self.owner_id);
        Doc {
            of: Ref {
                kind: Kind::File,
                id,
            },
            path: path_of(up),
            author: Some(self.owner_id),
            modified_at: self.mtime,
            places: nodes.chain([home]).collect(),
            body: self.body(readers),
            title: self.name,
        }
    }
}

fn path_of(up: &[Ancestor]) -> String {
    let folders = up.iter().skip(1).filter(|one| one.parent_id.is_some());
    folders.rev().map(|one| format!("/{}", one.name)).collect()
}

fn spot(trail: &[Crumb], granted: &[i64]) -> Spot {
    let is_granted = |crumb: &Crumb| granted.contains(&locate(Place::Node, crumb.id));
    let start = trail.iter().rposition(is_granted).unwrap_or_default();
    let (own, above) = trail[start..].split_last().unzip();
    let above = above.unwrap_or_default();
    let named = above.iter().filter(|crumb| !crumb.name.is_empty());
    Spot {
        path: named.map(|crumb| format!("/{}", crumb.name)).collect(),
        target: Target::File {
            parent: above.last().map(|crumb| crumb.id),
            folder: own.is_some_and(|crumb| crumb.is_dir),
        },
    }
}

pub(super) struct FileSource {
    db: Db,
    blobs: Blobs,
    readers: Readers,
}

impl FileSource {
    pub(super) const fn new(db: Db, blobs: Blobs, readers: Readers) -> Self {
        Self { db, blobs, readers }
    }
}

#[async_trait]
impl Source for FileSource {
    fn kind(&self) -> Kind {
        Kind::File
    }

    fn is_walked(&self) -> bool {
        true
    }

    async fn places(&self, c: &mut PgConnection, ctx: &Ctx<'_>) -> Result<Vec<i64>> {
        let me = ctx.require_person()?;
        if let Some(token) = ctx.actor.token() {
            let granted = roots(c, token).await?.into_iter();
            return Ok(granted.map(|node| locate(Place::Node, node)).collect());
        }
        let shared: Vec<i64> = sqlx::query_scalar(SHARED)
            .bind(me)
            .bind(unix_now())
            .fetch_all(c)
            .await?;
        let shared = shared.into_iter().map(|node| locate(Place::Node, node));
        Ok(shared.chain([locate(Place::Home, me)]).collect())
    }

    async fn visible(
        &self,
        c: &mut PgConnection,
        ctx: &Ctx<'_>,
        ids: &[i64],
    ) -> Result<HashSet<i64>> {
        let mut visible: Vec<i64> = sqlx::query_scalar(VISIBLE)
            .bind(ctx.require_person()?)
            .bind(ids)
            .bind(unix_now())
            .fetch_all(&mut *c)
            .await?;
        if let Some(token) = ctx.actor.token() {
            let inside = inside(c, token, &visible).await?;
            visible.retain(|id| inside.contains(id));
        }
        Ok(visible.into_iter().collect())
    }

    async fn sealed(
        &self,
        c: &mut PgConnection,
        ctx: &Ctx<'_>,
        ids: &[i64],
    ) -> Result<HashSet<i64>> {
        let lens = only(ctx.gate.lenses(&mut *c, &[ctx.actor]).await?)?;
        if ids.is_empty() || lens == Lens::new(|held| held) {
            return Ok(HashSet::new());
        }
        let found = find(c, ctx, Which::Ids(ids)).await?;
        Ok(found
            .into_iter()
            .filter(|entry| !entry.permissions.allows(Permissions::READ))
            .map(|entry| entry.node.id)
            .collect())
    }

    async fn spots(
        &self,
        c: &mut PgConnection,
        ctx: &Ctx<'_>,
        places: &[i64],
        ids: &[i64],
    ) -> Result<HashMap<i64, Spot>> {
        let mut trails = paths(c, ctx, ids).await?;
        let granted = ctx.actor.token().map_or(&[][..], |_| places);
        let mut spot_of = |id| spot(&trails.remove(&id).unwrap_or_default(), granted);
        Ok(ids.iter().map(|id| (*id, spot_of(*id))).collect())
    }

    async fn docs(&self, c: &mut PgConnection, ids: &[i64]) -> Result<Vec<Doc>> {
        let mut docs = Vec::with_capacity(ids.len());
        for id in ids {
            let row: Option<NodeRow> = sqlx::query_as(NODE)
                .bind(id)
                .fetch_optional(&mut *c)
                .await?;
            let Some(row) = row else {
                continue;
            };
            let up: Vec<Ancestor> = sqlx::query_as(ANCESTRY).bind(id).fetch_all(&mut *c).await?;
            docs.push(row.into_doc(*id, &up, &self.readers));
        }
        Ok(docs)
    }

    async fn below(&self, c: &mut PgConnection, id: i64) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar(BELOW).bind(id).fetch_all(c).await?)
    }

    async fn text(&self, id: i64, key: &str) -> Result<Option<String>> {
        let named: Option<(String, String)> = sqlx::query_as(NAMED_AS)
            .bind(id)
            .fetch_optional(&mut *self.db.connection().await?)
            .await?;
        let Some((name, mime)) = named else {
            return Ok(None);
        };
        let Some(reader) = self.readers.of(&name, &mime) else {
            return Ok(None);
        };
        reader.words(&self.blobs, key, (&name, &mime)).await
    }

    async fn count(&self, c: &mut PgConnection) -> Result<i64> {
        Ok(sqlx::query_scalar(COUNT).fetch_one(c).await?)
    }

    async fn after(&self, c: &mut PgConnection, last: i64, limit: u16) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar(AFTER)
            .bind(last)
            .bind(i64::from(limit))
            .fetch_all(c)
            .await?)
    }
}
