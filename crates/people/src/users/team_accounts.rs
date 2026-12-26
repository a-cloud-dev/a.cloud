use sqlx::PgConnection;

use acloud_base::Result;
use acloud_base::secret::random_token;

pub async fn add_team_account(
    c: &mut PgConnection,
    name: &str,
    quota: Option<i64>,
    at: i64,
) -> Result<i64> {
    let username = format!("~team-{}", random_token(16).to_lowercase());
    Ok(sqlx::query_scalar(
        "INSERT INTO users (username, display_name, password, is_disabled, is_team, quota_bytes, created_at)
         VALUES ($1, $2, '!', TRUE, TRUE, $3, $4) RETURNING id",
    )
    .bind(username)
    .bind(name)
    .bind(quota)
    .bind(at)
    .fetch_one(c)
    .await?)
}

pub async fn rename_team_account(c: &mut PgConnection, account: i64, name: &str) -> Result<()> {
    sqlx::query("UPDATE users SET display_name = $2 WHERE id = $1 AND is_team")
        .bind(account)
        .bind(name)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn set_team_quota(c: &mut PgConnection, account: i64, quota: Option<i64>) -> Result<()> {
    sqlx::query("UPDATE users SET quota_bytes = $2 WHERE id = $1 AND is_team")
        .bind(account)
        .bind(quota)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn remove_team_account(c: &mut PgConnection, account: i64) -> Result<()> {
    sqlx::query("DELETE FROM users WHERE id = $1 AND is_team")
        .bind(account)
        .execute(c)
        .await?;
    Ok(())
}
