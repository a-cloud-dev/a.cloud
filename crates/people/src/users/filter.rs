use super::{User, Users};
use acloud_base::Result;

#[derive(Clone, Debug, Default)]
pub struct UserFilter {
    pub search: String,
    pub admin: Option<bool>,
    pub disabled: Option<bool>,
    pub group: Option<i64>,
    pub second_factor: Option<bool>,
    pub department: Option<String>,
}

const MAX_DEPARTMENTS: i64 = 500;

impl Users {
    pub async fn departments(&self) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar(
            "SELECT department FROM users
             WHERE department <> '' AND NOT is_team AND deleted_at IS NULL
             GROUP BY department ORDER BY lower(department), department LIMIT $1",
        )
        .bind(MAX_DEPARTMENTS)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn filtered(
        &self,
        filter: &UserFilter,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<User>> {
        Ok(sqlx::query_as(
            "SELECT * FROM users u
             WHERE NOT is_team AND deleted_at IS NULL
               AND strpos(lower(concat_ws(' ', username, display_name, email, title, department)), lower($1)) > 0
               AND ($2::bool IS NULL OR is_admin = $2)
               AND ($3::bool IS NULL OR is_disabled = $3)
               AND ($4::bigint IS NULL OR EXISTS (SELECT FROM group_members WHERE group_id = $4 AND user_id = u.id))
               AND ($5::bool IS NULL OR $5 = (
                     EXISTS (SELECT FROM user_security WHERE user_id = u.id AND totp_confirmed_at IS NOT NULL)
                     OR EXISTS (SELECT FROM passkeys WHERE user_id = u.id)))
               AND ($6::text IS NULL OR department = $6)
             ORDER BY lower(display_name), id LIMIT $7 OFFSET $8",
        )
        .bind(&filter.search)
        .bind(filter.admin)
        .bind(filter.disabled)
        .bind(filter.group)
        .bind(filter.second_factor)
        .bind(&filter.department)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.db)
        .await?)
    }
}
