use super::{User, Users};
use acloud_base::Result;

#[derive(Clone, Debug, Default)]
pub struct UserFilter {
    pub search: String,
    pub admin: Option<bool>,
    pub disabled: Option<bool>,
    pub group: Option<i64>,
    pub second_factor: Option<bool>,
}

impl Users {
    pub async fn filtered(
        &self,
        filter: &UserFilter,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<User>> {
        Ok(sqlx::query_as(
            "SELECT * FROM users u
             WHERE NOT is_team AND deleted_at IS NULL
               AND strpos(lower(concat_ws(' ', username, display_name, email)), lower($1)) > 0
               AND ($2::bool IS NULL OR is_admin = $2)
               AND ($3::bool IS NULL OR is_disabled = $3)
               AND ($4::bigint IS NULL OR EXISTS (SELECT FROM group_members WHERE group_id = $4 AND user_id = u.id))
               AND ($5::bool IS NULL OR $5 = (
                     EXISTS (SELECT FROM user_security WHERE user_id = u.id AND totp_confirmed_at IS NOT NULL)
                     OR EXISTS (SELECT FROM passkeys WHERE user_id = u.id)))
             ORDER BY lower(display_name), id LIMIT $6 OFFSET $7",
        )
        .bind(&filter.search)
        .bind(filter.admin)
        .bind(filter.disabled)
        .bind(filter.group)
        .bind(filter.second_factor)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.db)
        .await?)
    }
}
