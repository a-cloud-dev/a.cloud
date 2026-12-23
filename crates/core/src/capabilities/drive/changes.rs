use sqlx::postgres::{PgArguments, PgQueryResult};
use sqlx::query::Query;
use sqlx::{PgConnection, Postgres};

use crate::capabilities::CapabilityResult;

const DIFF: &str = include_str!("../../../sql/plugins/file_watch_diff.sql");
const REMOVED: &str = include_str!("../../../sql/plugins/file_watch_removed.sql");
const KEEP: &str = include_str!("../../../sql/plugins/file_watch_keep.sql");
const EMIT: &str = include_str!("../../../sql/plugins/file_watch_emit.sql");

const MAX_NAMED: usize = 500;

#[derive(Clone, Copy)]
pub(super) struct Watch<'a> {
    pub scope: &'a str,
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub root: i64,
}

pub(super) struct Bound(Query<'static, Postgres, PgArguments>);

impl Watch<'_> {
    pub(super) fn bound(self, sql: &'static str) -> Bound {
        Bound(
            sqlx::query(sql)
                .bind(self.scope.to_owned())
                .bind(self.tenant.to_owned())
                .bind(self.plugin.to_owned())
                .bind(self.root),
        )
    }
}

impl Bound {
    pub(super) fn then(self, value: i64) -> Self {
        Self(self.0.bind(value))
    }

    pub(super) async fn execute(
        self,
        conn: &mut PgConnection,
    ) -> Result<PgQueryResult, sqlx::Error> {
        self.0.execute(conn).await
    }

    pub(super) async fn fetch_state(
        self,
        conn: &mut PgConnection,
    ) -> Result<Option<Seen>, sqlx::Error> {
        use sqlx::Row;
        let row = self.0.fetch_optional(conn).await?;
        row.map(|row| {
            Ok(Seen {
                is_gone: row.try_get(0)?,
                is_dir: row.try_get(1)?,
                unwalked_etag: row.try_get(2)?,
            })
        })
        .transpose()
    }
}

pub(super) struct Seen {
    pub is_gone: bool,
    pub is_dir: bool,
    pub unwalked_etag: Option<String>,
}

#[derive(Clone, Copy)]
pub(super) enum Change {
    Written(i64, bool),
    Gone(i64, bool),
}

impl Change {
    fn event(self, root: i64) -> (&'static str, &'static str, i64) {
        match self {
            Self::Written(node, is_dir) => ("file.changed", kind(is_dir), node),
            Self::Gone(node, true) if node == root => ("folder.withdrawn", "folder", node),
            Self::Gone(node, is_dir) => ("file.removed", kind(is_dir), node),
        }
    }
}

fn kind(is_dir: bool) -> &'static str {
    if is_dir { "folder" } else { "file" }
}

pub(super) async fn publish(
    conn: &mut PgConnection,
    watch: Watch<'_>,
    change: Change,
    now: i64,
) -> CapabilityResult<()> {
    let (name, subject, node) = change.event(watch.root);
    sqlx::query(EMIT)
        .bind(watch.scope)
        .bind(watch.tenant)
        .bind(watch.plugin)
        .bind(name)
        .bind(format!("{subject}:{node}"))
        .bind(subject)
        .bind(node.to_string())
        .bind(now)
        .execute(conn)
        .await?;
    Ok(())
}

type Node = (i64, Option<i64>, String, bool, String);

async fn differing(conn: &mut PgConnection, watch: Watch<'_>) -> CapabilityResult<Vec<Node>> {
    Ok(sqlx::query_as(DIFF)
        .bind(watch.scope)
        .bind(watch.tenant)
        .bind(watch.plugin)
        .bind(watch.root)
        .fetch_all(conn)
        .await?)
}

async fn keep(conn: &mut PgConnection, watch: Watch<'_>, nodes: &[Node]) -> CapabilityResult<()> {
    sqlx::query(KEEP)
        .bind(watch.scope)
        .bind(watch.tenant)
        .bind(watch.plugin)
        .bind(watch.root)
        .bind(nodes.iter().map(|node| node.0).collect::<Vec<_>>())
        .bind(nodes.iter().map(|node| node.1).collect::<Vec<_>>())
        .bind(nodes.iter().map(|node| node.2.clone()).collect::<Vec<_>>())
        .bind(nodes.iter().map(|node| node.3).collect::<Vec<_>>())
        .bind(nodes.iter().map(|node| node.4.clone()).collect::<Vec<_>>())
        .execute(conn)
        .await?;
    Ok(())
}

async fn removed(
    conn: &mut PgConnection,
    watch: Watch<'_>,
    changed: &[Node],
) -> CapabilityResult<Vec<(i64, bool)>> {
    let folders: Vec<i64> = changed
        .iter()
        .filter(|one| one.3)
        .map(|one| one.0)
        .collect();
    let present: Vec<i64> = changed.iter().map(|one| one.0).collect();
    Ok(sqlx::query_as(REMOVED)
        .bind(watch.scope)
        .bind(watch.tenant)
        .bind(watch.plugin)
        .bind(watch.root)
        .bind(folders)
        .bind(present)
        .fetch_all(conn)
        .await?)
}

pub(super) async fn first_walk(
    conn: &mut PgConnection,
    watch: Watch<'_>,
    chosen_etag: &str,
    now: i64,
) -> CapabilityResult<()> {
    let found = differing(conn, watch).await?;
    keep(conn, watch, &found).await?;
    match found.iter().find(|one| one.0 == watch.root) {
        Some(root) if root.4 != chosen_etag => {
            publish(conn, watch, Change::Written(watch.root, root.3), now).await
        }
        _ => Ok(()),
    }
}

pub(super) async fn follow(
    conn: &mut PgConnection,
    watch: Watch<'_>,
    notify: bool,
    now: i64,
) -> CapabilityResult<()> {
    let changed = differing(conn, watch).await?;
    if changed.is_empty() {
        return Ok(());
    }
    let gone = removed(conn, watch, &changed).await?;
    keep(conn, watch, &changed).await?;
    if !notify {
        return Ok(());
    }
    let files = changed.iter().filter(|one| !one.3);
    let written = files.map(|one| Change::Written(one.0, false));
    let left = gone
        .into_iter()
        .filter(|(_, is_dir)| !is_dir)
        .map(|(node, is_dir)| Change::Gone(node, is_dir));
    let changes: Vec<Change> = written.chain(left).collect();
    if changes.len() > MAX_NAMED {
        return publish(conn, watch, Change::Written(watch.root, true), now).await;
    }
    for change in changes {
        publish(conn, watch, change, now).await?;
    }
    Ok(())
}
