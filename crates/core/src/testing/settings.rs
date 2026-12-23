use sqlx::PgPool;

use crate::Result;

pub async fn hide(db: &PgPool) -> Result<()> {
    sqlx::query("ALTER TABLE settings RENAME TO settings_gone")
        .execute(db)
        .await?;
    Ok(())
}

pub async fn show(db: &PgPool) -> Result<()> {
    sqlx::query("ALTER TABLE settings_gone RENAME TO settings")
        .execute(db)
        .await?;
    Ok(())
}

pub async fn forget(db: &PgPool, key: &str) -> Result<()> {
    sqlx::query("DELETE FROM settings WHERE key = $1")
        .bind(key)
        .execute(db)
        .await?;
    Ok(())
}
