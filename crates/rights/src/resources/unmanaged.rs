use crate::AppRights;
use acloud_base::Result;
use acloud_people::By;

const AT_MOST: i64 = 200;

const LISTED: &str = concat!(
    "SELECT r.number, r.plugin_id AS plugin, r.kind, r.resource_id AS id,
        ARRAY(SELECT coalesce(u.display_name, g.name) FROM plugin_resource_shares s
              LEFT JOIN users u ON u.id = s.user_id LEFT JOIN groups g ON g.id = s.group_id
              WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
                    = (r.tenant, r.plugin_id, r.kind, r.resource_id) AND NOT s.everyone
              ORDER BY s.id LIMIT 5) AS shared_with
    FROM plugin_resources r
    JOIN unnest($1::text[], $2::text[]) AS active (plugin_id, kind) USING (plugin_id, kind)
    WHERE r.owner_id IS NULL
      AND NOT EXISTS (SELECT 1 FROM plugin_resources_left l WHERE l.number = r.number)
      AND CASE WHEN r.shared THEN NOT ",
    include_str!("../../sql/is_managed.sql"),
    "     ELSE EXISTS (SELECT 1 FROM plugin_resource_shares s
              WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
                    = (r.tenant, r.plugin_id, r.kind, r.resource_id)) END
    ORDER BY r.number LIMIT $3"
);

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Unmanaged {
    pub number: i64,
    pub plugin: String,
    pub kind: String,
    pub id: String,
    pub shared_with: Vec<String>,
}

impl AppRights {
    pub async fn unmanaged(&self, by: &By<'_>) -> Result<Vec<Unmanaged>> {
        self.iam.manager(by).await?;
        let kinds = self.plugin_kinds().await?;
        let (plugins, kinds): (Vec<String>, Vec<String>) = kinds
            .into_iter()
            .map(|active| (active.plugin, active.kind))
            .unzip();
        Ok(sqlx::query_as(LISTED)
            .bind(plugins)
            .bind(kinds)
            .bind(AT_MOST)
            .fetch_all(&self.db)
            .await?)
    }
}
