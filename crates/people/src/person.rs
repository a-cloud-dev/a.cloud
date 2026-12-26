#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Person {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub email_confirmed: bool,
    pub is_admin: bool,
    pub is_disabled: bool,
    pub quota_bytes: Option<i64>,
    pub created_at: i64,
    pub start_page: String,
}
