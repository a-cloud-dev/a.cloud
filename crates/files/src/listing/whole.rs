use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_base::{Actor, Ask, Ctx, Cursor, Error, Page, Place, Result, escape_like};
use sqlx::PgConnection;

use super::find::link_rows;
use super::folder::children;
use super::order::{Cut, Light, broken_cursor, cut};
use super::rows::{EntryRow, mounts, with_mount_names};
use super::{Of, Search, Timeline, View, Within};
use crate::names::normalize;
use crate::sql::query;
use crate::{Entry, seen};

query!(RECENT, "listing/recent.sql");
query!(STARRED, "listing/starred.sql");
query!(TRASHED, "listing/trashed.sql");
query!(MATCHING, "listing/matching.sql");
query!(TIMELINE, "listing/timeline.sql");
query!(LINK_CHILDREN, "listing/link_children.sql");

pub(super) const MAX_FOUND: usize = 1000;
const MAX_CANDIDATES: i64 = 2000;

pub(super) async fn page(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    of: Of<'_>,
    view: &View,
    ask: &Ask,
) -> Result<Page<Entry>> {
    if !view.is_plain() {
        let found = entries(c, ctx.actor, of, MAX_FOUND).await?;
        let cut = cut(found.iter().map(Light::from).collect(), view, ask)?;
        return Ok(chosen(found, cut, ask));
    }
    let start = match &ask.from {
        Place::Start => 0,
        Place::After(Cursor(count)) => count.parse::<usize>().map_err(|_| broken_cursor())?,
        Place::Showing(_) => return Err(broken_cursor()),
    };
    let is_timeline = matches!(of, Of::Timeline(_));
    let limit = usize::from(ask.limit.max(1));
    let end = start.saturating_add(if is_timeline {
        limit.min(MAX_FOUND)
    } else {
        limit
    });
    let reach = if is_timeline {
        end.saturating_add(1)
    } else if ask.has_total {
        MAX_FOUND
    } else {
        MAX_FOUND.min(end.saturating_add(1))
    };
    let found = entries(c, ctx.actor, of, reach).await?;
    Ok(Page {
        next: (found.len() > end).then(|| Cursor(end.to_string())),
        total: total(ask, found.len()),
        items: found.into_iter().skip(start).take(end - start).collect(),
    })
}

pub(super) fn chosen(found: Vec<Entry>, cut: Cut, ask: &Ask) -> Page<Entry> {
    let mut by_id: HashMap<i64, Entry> = found
        .into_iter()
        .map(|entry| (entry.node.id, entry))
        .collect();
    Page {
        items: cut.ids.iter().filter_map(|id| by_id.remove(id)).collect(),
        next: cut.next,
        total: total(ask, cut.total),
    }
}

fn total(ask: &Ask, found: usize) -> Option<i64> {
    ask.has_total
        .then(|| i64::try_from(found).unwrap_or(i64::MAX))
}

pub(super) async fn entries(
    c: &mut PgConnection,
    actor: Actor,
    of: Of<'_>,
    reach: usize,
) -> Result<Vec<Entry>> {
    let reach = i64::try_from(reach).unwrap_or(i64::MAX);
    let me = match (actor, of) {
        (Actor::Link(link), Of::Folder(id)) => return below_link(c, link, id).await,
        _ => actor.account().ok_or(Error::Forbidden)?,
    };
    let rows: Vec<EntryRow> = match of {
        Of::Folder(id) => return children(c, me, id, "", None).await,
        Of::Shared => return mounts(c, me).await,
        Of::Timeline(timeline) => in_time(c, me, timeline, reach).await?,
        Of::Matching(search) => matching(c, me, search, reach).await?,
        Of::Recent => {
            let query = sqlx::query_as(RECENT.as_str()).bind(me).bind(reach);
            query.fetch_all(&mut *c).await?
        }
        Of::Starred => of_person(c, me, &STARRED).await?,
        Of::Trashed => of_person(c, me, &TRASHED).await?,
    };
    with_mount_names(c, me, rows).await
}

async fn of_person(c: &mut PgConnection, me: i64, query: &str) -> Result<Vec<EntryRow>> {
    Ok(sqlx::query_as(query)
        .bind(me)
        .bind(unix_now())
        .fetch_all(c)
        .await?)
}

async fn matching(
    c: &mut PgConnection,
    me: i64,
    search: &Search<'_>,
    reach: i64,
) -> Result<Vec<EntryRow>> {
    let (within, folders) = match search.within {
        Within::Everything => ("any", &[][..]),
        Within::Own => ("root", &[][..]),
        Within::Shared => ("shared", &[][..]),
        Within::Folder(id) => ("folder", &[id][..]),
        Within::Below(folders) => ("below", folders),
    };
    let types: Vec<String> = search.types.iter().map(|one| like_type(one)).collect();
    Ok(sqlx::query_as(MATCHING.as_str())
        .bind(me)
        .bind(unix_now())
        .bind(format!("%{}%", escape_like(&normalize(search.text.trim()))))
        .bind(reach)
        .bind(MAX_CANDIDATES)
        .bind(within)
        .bind(folders)
        .bind(search.is_dir)
        .bind(types)
        .persistent(false)
        .fetch_all(c)
        .await?)
}

async fn in_time(
    c: &mut PgConnection,
    me: i64,
    timeline: &Timeline<'_>,
    reach: i64,
) -> Result<Vec<EntryRow>> {
    let (firsts, lasts): (Vec<i64>, Vec<i64>) = timeline.spans.iter().copied().unzip();
    let types: Vec<String> = timeline.types.iter().map(|one| like_type(one)).collect();
    let rows: Vec<EntryRow> = sqlx::query_as(TIMELINE.as_str())
        .bind(me)
        .bind(unix_now())
        .bind(timeline.below)
        .bind(firsts.iter().min())
        .bind(lasts.iter().max())
        .bind(&firsts)
        .bind(&lasts)
        .bind(types)
        .bind(reach)
        .bind(timeline.is_starred)
        .persistent(false)
        .fetch_all(&mut *c)
        .await?;
    if let Some(folder) = timeline.below.filter(|_| rows.is_empty()) {
        seen::reachable(c, me, folder).await?;
    }
    Ok(rows)
}

fn like_type(media_type: &str) -> String {
    let literal = escape_like(&media_type.to_ascii_lowercase());
    match literal.strip_suffix("/*") {
        Some(major) => format!("{major}/%"),
        None => literal,
    }
}

async fn below_link(c: &mut PgConnection, link: i64, folder: i64) -> Result<Vec<Entry>> {
    let rows: Vec<EntryRow> = sqlx::query_as(LINK_CHILDREN.as_str())
        .bind(link)
        .bind(unix_now())
        .bind([folder].as_slice())
        .fetch_all(&mut *c)
        .await?;
    if rows.is_empty() && link_rows(c, link, &[folder]).await?.is_empty() {
        return Err(Error::NotFound);
    }
    Ok(rows.into_iter().map(Entry::from).collect())
}

#[cfg(test)]
mod tests {
    use super::like_type;

    #[test]
    fn media_types_become_patterns() {
        assert_eq!(like_type("image/*"), "image/%");
        assert_eq!(like_type("Text/x_y"), "text/x\\_y");
    }
}
