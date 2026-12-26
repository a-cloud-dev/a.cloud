use acloud_base::secret::unix_now;
use acloud_base::{Ask, Cursor, Error, Page, Place, Result};
use sqlx::PgConnection;

use super::order::{Light, broken_cursor, cut};
use super::rows::{ChildRow, mounts, named};
use super::whole::chosen;
use super::{View, counts_of};
use crate::sql::query;
use crate::{Entry, seen};

query!(CHILDREN, "listing/children.sql");
query!(CHILDREN_BY_IDS, "listing/children_by_ids.sql");
query!(INDEX, "listing/index.sql");

#[derive(sqlx::FromRow)]
struct Indexed {
    #[sqlx(flatten)]
    item: Light,
    is_home: Option<bool>,
}

pub(super) async fn by_name(
    c: &mut PgConnection,
    me: i64,
    folder: i64,
    ask: &Ask,
) -> Result<Page<Entry>> {
    let after: &str = match &ask.from {
        Place::Start => "",
        Place::After(Cursor(name)) => name,
        Place::Showing(_) => return Err(broken_cursor()),
    };
    let limit = usize::from(ask.limit.max(1));
    let most = i64::from(ask.limit.max(1)) + 1;
    let mut items = children(c, me, folder, after, Some(most)).await?;
    let has_more = items.len() > limit;
    items.truncate(limit);
    let last = items.last().filter(|_| has_more);
    let total = if ask.has_total {
        let counts = counts_of(c, me, &[folder]).await?;
        counts.get(&folder).map(|found| found.folders + found.files)
    } else {
        None
    };
    Ok(Page {
        next: last.map(|entry| Cursor(entry.name.clone())),
        items,
        total,
    })
}

pub(super) async fn children(
    c: &mut PgConnection,
    me: i64,
    folder: i64,
    after: &str,
    most: Option<i64>,
) -> Result<Vec<Entry>> {
    let rows: Vec<ChildRow> = sqlx::query_as(CHILDREN.as_str())
        .bind(me)
        .bind(unix_now())
        .bind(folder)
        .bind(after)
        .bind(most)
        .fetch_all(&mut *c)
        .await?;
    if rows.is_empty() {
        seen::reachable(c, me, folder).await?;
    }
    let (mounted, own): (Vec<ChildRow>, Vec<ChildRow>) =
        rows.into_iter().partition(|child| child.row.is_mount);
    let mounted = named(mounted)
        .into_iter()
        .filter(|entry| entry.name.as_str() > after);
    let mut items: Vec<Entry> = own.into_iter().map(|child| child.row.into()).collect();
    items.extend(mounted);
    items.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(items)
}

pub(super) async fn ordered(
    c: &mut PgConnection,
    me: i64,
    folder: i64,
    view: &View,
    ask: &Ask,
) -> Result<Page<Entry>> {
    let (items, mut found) = index(c, me, folder).await?;
    let cut = cut(items, view, ask)?;
    let rows: Vec<ChildRow> = sqlx::query_as(CHILDREN_BY_IDS.as_str())
        .bind(me)
        .bind(unix_now())
        .bind(folder)
        .bind(&cut.ids)
        .fetch_all(c)
        .await?;
    found.extend(rows.into_iter().map(|child| Entry::from(child.row)));
    Ok(chosen(found, cut, ask))
}

pub(super) async fn index(
    c: &mut PgConnection,
    me: i64,
    folder: i64,
) -> Result<(Vec<Light>, Vec<Entry>)> {
    let rows: Vec<Indexed> = sqlx::query_as(INDEX.as_str())
        .bind(me)
        .bind(unix_now())
        .bind(folder)
        .fetch_all(&mut *c)
        .await?;
    let is_home = rows
        .iter()
        .find_map(|row| row.is_home)
        .ok_or(Error::NotFound)?;
    let mounted = if is_home {
        mounts(c, me).await?
    } else {
        Vec::new()
    };
    let items = rows
        .into_iter()
        .filter(|row| row.is_home.is_none())
        .map(|row| row.item)
        .chain(mounted.iter().map(Light::from))
        .collect();
    Ok((items, mounted))
}
