use sqlx::PgConnection;

use super::stopped::Stopped;

const ONE: &str = "SELECT m.manager_id AS manager, m.set_name, m.since,
        wanted.id AS name, s.what, coalesce(u.display_name, '') AS by, s.why, s.stopped_at AS at,
        ARRAY(SELECT e.manager_id FROM plugin_management_ended e
            WHERE e.plugin_id = wanted.id AND e.allowed_at IS NULL
            ORDER BY e.ended_at DESC, e.manager_id) AS ended
    FROM (SELECT $1::text AS id) wanted
    LEFT JOIN plugin_management m ON m.plugin_id = wanted.id
    LEFT JOIN plugin_stops s ON s.plugin_id = wanted.id
    LEFT JOIN users u ON u.id = s.stopped_by";

#[derive(sqlx::FromRow)]
struct Row {
    manager: Option<String>,
    set_name: Option<String>,
    since: Option<i64>,
    name: String,
    what: Option<String>,
    by: String,
    why: Option<String>,
    at: Option<i64>,
    ended: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    pub manager: String,
    pub set: String,
    pub since: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OneManaged {
    pub holder: Option<Holder>,
    pub stop: Option<Stopped>,
    pub ended: Vec<String>,
}

pub async fn one_managed(c: &mut PgConnection, app: &str) -> acloud_base::Result<OneManaged> {
    let row: Row = sqlx::query_as(ONE).bind(app).fetch_one(c).await?;
    let holder = row.manager.zip(row.set_name).zip(row.since);
    let stop = row.what.zip(row.why).zip(row.at);
    Ok(OneManaged {
        holder: holder.map(|((manager, set), since)| Holder {
            manager,
            set,
            since,
        }),
        stop: stop.map(|((what, why), at)| Stopped {
            name: row.name,
            what,
            by: row.by,
            why,
            at,
        }),
        ended: row.ended,
    })
}
