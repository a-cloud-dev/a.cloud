use std::collections::BTreeSet;

use sqlx::PgConnection;

use crate::iam::Lenses;
use crate::secret::unix_now;
use acloud_files::Permissions;

const COVERING: &str = include_str!("../../../sql/plugins/covering_file_grants.sql");

pub(in crate::capabilities) struct Asked<'a> {
    pub(in crate::capabilities) tenant: &'a str,
    pub(in crate::capabilities) plugin: &'a str,
    pub(in crate::capabilities) acting: Option<i64>,
    pub(in crate::capabilities) node: i64,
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
pub(in crate::capabilities) struct Cover {
    pub(super) grantor: i64,
    pub(super) since: i64,
    pub(super) viewer: i64,
    pub(super) is_write_given: bool,
    viewer_may: Permissions,
    is_dir: bool,
}

pub(super) const fn needed_to_write(is_dir: bool) -> Permissions {
    if is_dir {
        Permissions::CREATE
    } else {
        Permissions::UPDATE
    }
}

impl Cover {
    pub(in crate::capabilities) fn is_writable(&self) -> bool {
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

pub(in crate::capabilities) async fn covers(
    conn: &mut PgConnection,
    asked: &[Asked<'_>],
) -> crate::Result<Vec<Option<Cover>>> {
    let mut covers = vec![None; asked.len()];
    if asked.is_empty() {
        return Ok(covers);
    }
    let rows: Vec<Row> = sqlx::query_as(COVERING)
        .bind(asked.iter().map(|one| one.node).collect::<Vec<_>>())
        .bind(asked.iter().map(|one| one.tenant).collect::<Vec<_>>())
        .bind(asked.iter().map(|one| one.plugin).collect::<Vec<_>>())
        .bind(asked.iter().map(|one| one.acting).collect::<Vec<_>>())
        .bind(unix_now())
        .fetch_all(&mut *conn)
        .await?;
    let people: BTreeSet<i64> = rows
        .iter()
        .flat_map(|row| [row.grantor, row.viewer])
        .collect();
    let lenses = Lenses::load(conn, &people).await?;
    for row in &rows {
        let place = usize::try_from(row.place - 1).unwrap_or(usize::MAX);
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
    Ok(covers)
}
