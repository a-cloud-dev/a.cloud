use acloud_base::{Db, set_settings, settings};
use sqlx::PgPool;

use crate::Result;

pub async fn store(db: &Db, key: &str, value: &str) -> Result<()> {
    let mut tx = db.begin();
    set_settings(&mut tx, &[(key, Some(value))]).await?;
    tx.commit().await
}

pub async fn stored(db: &Db, key: &str) -> Result<Option<String>> {
    let mut c = db.connection().await?;
    Ok(settings(&mut c, &[key]).await?.remove(key))
}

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
