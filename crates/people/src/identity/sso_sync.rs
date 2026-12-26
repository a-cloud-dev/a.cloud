use sqlx::PgPool;

use super::sso::SsoClaims;
use crate::users::{User, UserUpdate, Users};
use acloud_base::Result;

pub(super) async fn attributes(
    db: &PgPool,
    users: &Users,
    claims: &SsoClaims,
    user: User,
) -> Result<User> {
    let display_name = claims
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map_or_else(
            || user.display_name.clone(),
            |name| name.chars().take(120).collect(),
        );
    let quota = claims.quota_bytes.or(user.quota_bytes);
    let user = match claims.email.as_deref().filter(|_| claims.email_verified) {
        Some(email) if users.confirm_verified_email(user.id, email).await? => User {
            email_confirmed: true,
            ..user
        },
        _ => user,
    };
    if display_name != user.display_name || quota != user.quota_bytes {
        sqlx::query("UPDATE users SET display_name = $2, quota_bytes = $3 WHERE id = $1")
            .bind(user.id)
            .bind(&display_name)
            .bind(quota)
            .execute(db)
            .await?;
    }
    let wanted_admin = claims.is_admin.unwrap_or(user.is_admin);
    if wanted_admin == user.is_admin {
        return Ok(User {
            display_name,
            quota_bytes: quota,
            ..user
        });
    }
    let update = UserUpdate {
        display_name,
        email: user.email.clone(),
        is_admin: wanted_admin,
        is_disabled: user.is_disabled,
        quota_bytes: quota,
    };
    match users.update(user.id, &update).await {
        Ok(updated) => Ok(updated),
        Err(acloud_base::Error::Invalid { .. }) => users.find(user.id).await,
        Err(error) => Err(error),
    }
}
