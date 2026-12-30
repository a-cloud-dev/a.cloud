use std::collections::BTreeSet;

use sqlx::PgConnection;

use crate::iam::Lenses;
use crate::secret::unix_now;
use acloud_files::Permissions;
use acloud_rights::zones::is_app_closed_in;

const COVERING: &str = include_str!("../../sql/plugins/covering_file_grants.sql");
const COVERING_BY_KIND: &str = include_str!("../../sql/plugins/covering_kind_grants.sql");

pub struct Asked<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub acting: Option<i64>,
    pub node: i64,
    pub with_kinds: bool,
}

#[derive(Clone, sqlx::FromRow)]
struct Row {
    place: i64,
    grantor: i64,
    can_write: bool,
    given_at: i64,
    is_dir: bool,
    viewer: i64,
    given_bits: Option<i32>,
    grantor_bits: Option<i32>,
    viewer_bits: Option<i32>,
}

#[derive(Clone, Copy)]
pub struct Cover {
    pub grantor: i64,
    pub since: i64,
    pub viewer: i64,
    pub is_write_given: bool,
    viewer_may: Permissions,
    is_dir: bool,
}

pub const fn needed_to_write(is_dir: bool) -> Permissions {
    if is_dir {
        Permissions::CREATE
    } else {
        Permissions::UPDATE
    }
}

impl Cover {
    pub fn is_writable(&self) -> bool {
        self.is_write_given && self.viewer_may.allows(needed_to_write(self.is_dir))
    }
}

fn cover_of(row: &Row, lenses: &Lenses) -> Option<Cover> {
    let through = |person: i64, bits: Option<i32>| {
        Permissions::from_bits(lenses.of(person).effective(bits.unwrap_or(0)))
    };
    let given = through(row.grantor, row.given_bits);
    let grantor_may = through(row.grantor, row.grantor_bits);
    let viewer_may = through(row.viewer, row.viewer_bits);
    let is_readable = [given, grantor_may, viewer_may]
        .iter()
        .all(|may| may.allows(Permissions::READ));
    is_readable.then(|| Cover {
        grantor: row.grantor,
        since: row.given_at,
        viewer: row.viewer,
        is_write_given: row.can_write
            && (given.allows(Permissions::UPDATE) || given.allows(Permissions::CREATE)),
        viewer_may,
        is_dir: row.is_dir,
    })
}

async fn rows_of(
    conn: &mut PgConnection,
    query: &'static str,
    asked: &[(usize, &Asked<'_>)],
) -> crate::Result<Vec<Row>> {
    if asked.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows: Vec<Row> = sqlx::query_as(query)
        .bind(asked.iter().map(|(_, one)| one.node).collect::<Vec<_>>())
        .bind(asked.iter().map(|(_, one)| one.tenant).collect::<Vec<_>>())
        .bind(asked.iter().map(|(_, one)| one.plugin).collect::<Vec<_>>())
        .bind(asked.iter().map(|(_, one)| one.acting).collect::<Vec<_>>())
        .bind(unix_now())
        .fetch_all(&mut *conn)
        .await?;
    for row in &mut rows {
        let within = usize::try_from(row.place - 1).unwrap_or(usize::MAX);
        let place = asked.get(within).map_or(usize::MAX, |(place, _)| *place);
        row.place = i64::try_from(place).unwrap_or(i64::MAX);
    }
    Ok(rows)
}

async fn settle(
    conn: &mut PgConnection,
    rows: &[Row],
    covers: &mut [Option<Cover>],
) -> crate::Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let people: BTreeSet<i64> = rows
        .iter()
        .flat_map(|row| [row.grantor, row.viewer])
        .collect();
    let lenses = Lenses::load(conn, &people).await?;
    for row in rows {
        let place = usize::try_from(row.place).unwrap_or(usize::MAX);
        let Some(best) = covers.get_mut(place) else {
            continue;
        };
        let is_settled = best.is_some_and(|cover: Cover| cover.is_write_given);
        if is_settled {
            continue;
        }
        if let Some(found) = cover_of(row, &lenses)
            && (best.is_none() || found.is_write_given)
        {
            *best = Some(found);
        }
    }
    Ok(())
}

pub async fn covers(
    conn: &mut PgConnection,
    asked: &[Asked<'_>],
) -> crate::Result<Vec<Option<Cover>>> {
    let mut covers = vec![None; asked.len()];
    let all: Vec<(usize, &Asked<'_>)> = asked.iter().enumerate().collect();
    let rows = rows_of(conn, COVERING, &all).await?;
    settle(conn, &rows, &mut covers).await?;
    let open: Vec<(usize, &Asked<'_>)> = all
        .into_iter()
        .filter(|(place, one)| one.with_kinds && covers.get(*place).is_some_and(Option::is_none))
        .collect();
    let rows = rows_of(conn, COVERING_BY_KIND, &open).await?;
    settle(conn, &rows, &mut covers).await?;
    Ok(covers)
}

pub async fn covers_by_kind(
    conn: &mut PgConnection,
    asked: &[Asked<'_>],
) -> crate::Result<Vec<Option<Cover>>> {
    let mut covers = vec![None; asked.len()];
    let all: Vec<(usize, &Asked<'_>)> = asked.iter().enumerate().collect();
    let rows = rows_of(conn, COVERING_BY_KIND, &all).await?;
    settle(conn, &rows, &mut covers).await?;
    Ok(covers)
}

pub async fn files_open_from(c: &mut PgConnection, zone: &str) -> crate::Result<bool> {
    Ok(!is_app_closed_in(c, "files", zone).await?)
}
