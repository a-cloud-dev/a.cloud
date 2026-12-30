use super::kept::{Decision, Kept};
use crate::AppRights;
use acloud_base::Result;
use acloud_people::By;

const PER_APP: i64 = 50;

const LISTED: &str = concat!(
    "WITH active AS (SELECT * FROM unnest($1::text[], $2::text[]) AS a (plugin_id, kind)),
    found AS (
        SELECT r.number, r.created_at AS since FROM plugin_resources r
        JOIN active USING (plugin_id, kind)
        WHERE NOT EXISTS (SELECT 1 FROM plugin_resources_kept k WHERE k.number = r.number) AND ",
    include_str!("../../sql/lacks_a_manager.sql"),
    " AND NOT (r.shared AND ",
    include_str!("../../sql/is_managed.sql"),
    ")
        UNION
        SELECT k.number, k.left_at FROM plugin_resources_kept k
        JOIN plugin_resources r USING (number) JOIN plugins p ON p.id = r.plugin_id
        UNION
        SELECT r.number, r.created_at FROM plugin_resources r JOIN plugins p ON p.id = r.plugin_id
        WHERE NOT EXISTS (SELECT 1 FROM plugin_resource_shares s
                WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
                      = (r.tenant, r.plugin_id, r.kind, r.resource_id)) AND ",
    include_str!("../../sql/has_not_answered.sql"),
    "
    ),
    placed AS (
        SELECT r.*, f.since, count(*) OVER (PARTITION BY r.plugin_id) AS of_app,
            row_number() OVER (PARTITION BY r.plugin_id ORDER BY (",
    include_str!("../../sql/has_not_answered.sql"),
    ") DESC, f.since, r.number) AS place
        FROM found f JOIN plugin_resources r USING (number)
    )
    SELECT r.number, r.plugin_id AS plugin, r.kind, r.resource_id AS id, r.created_at, r.of_app,
        EXISTS (SELECT 1 FROM plugin_component_live_members m
            JOIN plugin_component_scopes s
                ON s.scope = m.scope AND s.active_generation = m.generation
            WHERE m.plugin_id = r.plugin_id) AS is_on,
        ARRAY(SELECT coalesce(u.display_name, g.name) FROM plugin_resource_shares s
              LEFT JOIN users u ON u.id = s.user_id LEFT JOIN groups g ON g.id = s.group_id
              WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
                    = (r.tenant, r.plugin_id, r.kind, r.resource_id) AND NOT s.everyone
              ORDER BY s.id LIMIT 5) AS shared_with,
        k.name, k.size, k.decided, k.decided_at,
        coalesce(k.left_at, (SELECT min(l.held_at) FROM plugin_resources_left l
            WHERE l.number = r.number AND NOT EXISTS (SELECT 1 FROM plugin_resource_shares s
                WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
                      = (r.tenant, r.plugin_id, r.kind, r.resource_id)))) AS left_at,
        ",
    include_str!("../../sql/has_not_answered.sql"),
    " AS is_unanswered,
        k.decided IS NOT NULL AND NOT EXISTS (
            SELECT 1 FROM plugin_work w
            WHERE (w.scope, w.tenant, w.plugin_id, w.kind, w.job_key)
                  = (r.tenant, r.tenant, r.plugin_id, 'event', r.number::text)
              AND w.name IN ('thing.handed-over', 'thing.deleted')
              AND w.attempts = 0 AND NOT w.payload ? 'again') AS may_be_done
    FROM placed r LEFT JOIN plugin_resources_kept k USING (number)
    WHERE r.place <= $3
    ORDER BY r.plugin_id, r.place"
);

const SAID_OF: &str = "SELECT r.plugin_id, coalesce(k.name, r.kind) FROM plugin_resources r
    LEFT JOIN plugin_resources_kept k USING (number) WHERE number = $1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmanaged {
    pub number: i64,
    pub plugin: String,
    pub kind: String,
    pub id: String,
    pub created_at: i64,
    pub shared_with: Vec<String>,
    pub of_app: i64,
    pub is_on: bool,
    pub is_unanswered: bool,
    pub left: Option<Kept>,
}

#[derive(sqlx::FromRow)]
struct Row {
    number: i64,
    plugin: String,
    kind: String,
    id: String,
    created_at: i64,
    shared_with: Vec<String>,
    of_app: i64,
    is_on: bool,
    is_unanswered: bool,
    name: Option<String>,
    size: Option<i64>,
    left_at: Option<i64>,
    decided: Option<Decision>,
    decided_at: Option<i64>,
    may_be_done: bool,
}

impl From<Row> for Unmanaged {
    fn from(row: Row) -> Self {
        Self {
            number: row.number,
            plugin: row.plugin,
            kind: row.kind,
            id: row.id,
            created_at: row.created_at,
            shared_with: row.shared_with,
            of_app: row.of_app,
            is_on: row.is_on,
            is_unanswered: row.is_unanswered,
            left: row.left_at.map(|left_at| Kept {
                name: row.name,
                size: row.size,
                left_at,
                decided: row.decided,
                decided_at: row.decided_at,
                may_be_done: row.may_be_done,
            }),
        }
    }
}

impl AppRights {
    pub async fn said_of(&self, number: i64) -> Result<Option<(String, String)>> {
        Ok(sqlx::query_as(SAID_OF)
            .bind(number)
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn unmanaged(&self, by: &By<'_>) -> Result<Vec<Unmanaged>> {
        self.iam.manager(by).await?;
        let kinds = self.plugin_kinds().await?;
        let (plugins, kinds): (Vec<String>, Vec<String>) = kinds
            .into_iter()
            .map(|active| (active.plugin, active.kind))
            .unzip();
        let found: Vec<Row> = sqlx::query_as(LISTED)
            .bind(plugins)
            .bind(kinds)
            .bind(PER_APP)
            .fetch_all(&self.db)
            .await?;
        Ok(found.into_iter().map(Unmanaged::from).collect())
    }
}
